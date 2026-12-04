/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::{BTreeSet, HashMap};

use syn::{ext::IdentExt, Ident, Path};

use crate::{
    paths::{path_string, LookupCache},
    Ir, IrChanges, Item, Module, Namespace, RPath, Result,
};

/// Make paths to the original items of remote types resolve to the remote types
///
/// Remote types are declared next to a `use` statement or type alias for the original item,
/// for example `use url::Url` followed by `#[uniffi::remote(Object)] pub struct Url;`.
/// Other modules can use any path to the original item to refer to the remote type.
///
/// If we find the original item in a crate that we parsed,
/// then add a [Item::LinkRemoteType] to the module of the original item.
/// After that, normal path resolution finds the remote type.
/// This is similar to how custom types move to the module of their Rust type.
/// We add a link rather than moving the remote type,
/// since the metadata for a remote type uses the module that it was declared in.
///
/// If we can't find the original item, then only the path from the `use` statement or type alias
/// works.  Those are stored in [Ir::remote_type_paths].
/// This is always the case for `std`, since we don't parse it.
/// It also happens for items that a macro generates or that are behind a feature that's not enabled.
///
/// Returns the names of the crates that we couldn't follow a path into.
pub fn resolve_remote_items(ir: &mut Ir) -> Result<BTreeSet<String>> {
    let mut changes = IrChanges::default();
    let mut cache = LookupCache::default();
    let mut remote_type_paths: HashMap<String, Vec<Path>> = HashMap::new();

    let mut stack = Vec::from_iter(ir.crate_roots_and_paths().map(|(path, _)| path));
    while let Some(module_path) = stack.pop() {
        let module = module_path.module()?;
        for item in module.items.iter() {
            if let Item::Module(_) = item {
                stack.push(module_path.append_child(item));
                continue;
            }
            if !item.is_remote_type() {
                continue;
            }
            let Some(ident) = item.ident() else {
                continue;
            };
            let mut remote_path = module_path.append_child(item).syn_path();
            // Links live in other crates, make sure they don't resolve to an item there.
            remote_path.leading_colon = Some(Default::default());

            let Some((original_module, original_ident)) =
                module_path.original_item(ir, &mut cache, &ident)?
            else {
                // We couldn't find the original item
                for original_path in module_path.original_paths(&ident)? {
                    let remote_paths = remote_type_paths.entry(original_path).or_default();
                    if !remote_paths.contains(&remote_path) {
                        remote_paths.push(remote_path.clone());
                    }
                }
                continue;
            };
            // `resolve_items` can run multiple times, only add the link once.
            let has_link = original_module.items.iter().any(|i| match i {
                Item::LinkRemoteType(link_ident, link_path) => {
                    *link_ident == original_ident && *link_path == remote_path
                }
                _ => false,
            });
            if !has_link {
                changes.add(
                    original_module.id,
                    Item::LinkRemoteType(original_ident, remote_path),
                );
            }
        }
    }

    let unparsed_crates = BTreeSet::from_iter(cache.unknown_crates);
    changes.apply(ir)?;
    ir.remote_type_paths = remote_type_paths;
    Ok(unparsed_crates)
}

impl<'ir> RPath<'ir> {
    /// Paths to the original item for the remote type named `ident` in this module
    ///
    /// These come from a `use` statement that imports the item as `ident`, or from a type alias
    /// named `ident`.
    fn original_paths(&self, ident: &Ident) -> Result<Vec<String>> {
        let module = self.module()?;
        let use_path = |ident: &Ident| {
            module.items.iter().find_map(|item| match item {
                Item::UseItem(use_item) if use_item.ident == *ident => Some(&use_item.path),
                _ => None,
            })
        };
        let mut paths = Vec::from_iter(use_path(ident).map(path_string));
        for item in module.items.iter() {
            let Item::Type(alias) = item else {
                continue;
            };
            if alias.ident != *ident {
                continue;
            }
            let syn::Type::Path(type_path) = &*alias.ty else {
                continue;
            };
            let mut target = path_string(&type_path.path);
            // Expand the first segment if it was imported, for example `type Count = Value` with
            // `use other_crate::Value` gives `other_crate::Value`.
            let first_ident = type_path.path.segments[0].ident.unraw();
            if let Some(use_path) = use_path(&first_ident) {
                target = target.replacen(&first_ident.to_string(), &path_string(use_path), 1);
            }
            paths.push(target);
        }
        Ok(paths)
    }

    /// Find the original item for the remote type named `ident` in this module
    ///
    /// This follows `use` statements and type aliases as far as it can,
    /// which stops at the first crate that we didn't parse.
    /// Returns the module and ident of the last item that it found.
    fn original_item(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        ident: &Ident,
    ) -> Result<Option<(&'ir Module, Ident)>> {
        let mut seen: Vec<Self> = vec![];
        let mut next = self
            .child(ir, cache, ident, Namespace::NonUniffiType)
            .map(|child| child.path);
        loop {
            let path = match next {
                Ok(path) if !seen.contains(&path) => path,
                Ok(_) => break,
                Err(e) if e.is_not_found() || e.is_cycle_detected() => break,
                Err(e) => return Err(e),
            };
            seen.push(path.clone());
            // Only follow type aliases for a plain path.
            // `type Alias = Generic<T>` is not the same item as `Generic`.
            let Item::Type(alias) = path.item()? else {
                break;
            };
            let syn::Type::Path(ty) = &*alias.ty else {
                break;
            };
            if ty.qself.is_some() || ty.path.segments.iter().any(|seg| !seg.arguments.is_none()) {
                break;
            }
            next = path
                .parent()?
                .resolve(ir, cache, &ty.path, Namespace::NonUniffiType);
        }
        let Some(original) = seen.pop() else {
            return Ok(None);
        };
        let Some(original_ident) = original.item()?.ident() else {
            return Ok(None);
        };
        let original_module = original.parent()?.module()?;
        if original_module.id == self.module()?.id && original_ident == *ident {
            // We only found the type alias next to the remote type,
            // which already resolves to the remote type.
            return Ok(None);
        }
        Ok(Some((original_module, original_ident)))
    }
}
