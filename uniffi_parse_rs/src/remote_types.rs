/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::{BTreeSet, HashMap, HashSet};

use syn::{ext::IdentExt, spanned::Spanned, Path};

use crate::{paths::LookupCache, Error, ErrorKind::*, Ir, Item, Namespace, RPath, Result};

/// Find the original items of remote types
///
/// Remote types are declared next to a `use` statement or type alias for the original item,
/// for example `use url::Url` followed by `#[uniffi::remote(Object)] pub struct Url;`.
/// Other modules in the crate can use any path to the original item to refer to the remote type.
///
/// This sets [Ir::remote_type_paths], which maps the original items to the remote types.
/// Type resolution uses it for paths that lead to a non-UniFFI item or that aren't found.
///
/// If we can't find the original item, then the entry is for the path that wasn't found.
/// The crate from that path is added to [Ir::unparsed_crates], parsing it could find the item.
/// That's not always possible: we never parse `std`, a macro could generate the item
/// or it could be behind a feature that isn't enabled.
pub fn resolve_remote_items(ir: &mut Ir) -> Result<()> {
    let mut cache = LookupCache::default();
    let mut remote_type_paths = HashMap::new();
    let mut unparsed_crates = BTreeSet::new();
    let mut other_paths = vec![];

    let mut stack = Vec::from_iter(ir.crate_roots_and_paths().map(|(path, _)| path));
    while let Some(module_path) = stack.pop() {
        for item in module_path.module()?.items.iter() {
            let remote_type = match item {
                Item::Module(_) => {
                    stack.push(module_path.append_child(item));
                    continue;
                }
                // `use_remote_type!` makes a remote type from another crate work in this crate
                Item::UseRemoteType(path) => {
                    match module_path.resolve(ir, &mut cache, path, Namespace::Type) {
                        Ok(remote_type) => match remote_type.item()? {
                            item if item.is_remote_type() => remote_type,
                            // The path leads to the original item or a type alias.
                            // Check these once we know all remote types.
                            Item::NonUniffi(_, _) | Item::Type(_) => {
                                other_paths.push((module_path.clone(), path, remote_type));
                                continue;
                            }
                            // A UDL type can be valid, but we don't know the remote type for those
                            Item::Udl(_) => continue,
                            // Any other item isn't a remote type, for example a derived record
                            _ => {
                                return Err(Error::new(
                                    module_path.file_id(),
                                    path.span(),
                                    ExpectedRemoteType,
                                ))
                            }
                        },
                        // The crate that declares the remote type wasn't parsed
                        Err(e) if e.is_not_found() => continue,
                        Err(e) => return Err(e),
                    }
                }
                item if item.is_remote_type() => module_path.append_child(item),
                _ => continue,
            };
            let original_path = match resolve_original_item(ir, &mut cache, &remote_type) {
                Ok(original) => original.path_string(),
                Err(e) => match e.kind {
                    NotFound(path) => {
                        if let Some((crate_name, _)) = path.split_once("::") {
                            unparsed_crates.insert(crate_name.to_string());
                        }
                        path
                    }
                    _ => return Err(e),
                },
            };
            let mut remote_path = remote_type.syn_path();
            // This path is resolved from other modules
            remote_path.leading_colon = Some(Default::default());
            remote_type_paths.insert((module_path.crate_name()?, original_path), remote_path);
        }
    }

    // `use_remote_type!` needs the path to the remote type declaration.
    // Other paths are only an error if we found a declaration in that crate.
    // It could also be in a UDL file, which isn't loaded yet.
    for (module_path, path, item) in other_paths {
        let crate_name = path.segments[0].ident.unraw().to_string();
        let original_path = match resolve_original_item(ir, &mut cache, &item) {
            Ok(original) => original.path_string(),
            Err(e) => match e.kind {
                NotFound(path) => path,
                _ => return Err(e),
            },
        };
        let Some(remote_path) = remote_type_paths.get(&(crate_name, original_path)) else {
            continue;
        };
        let remote_type = module_path.resolve(ir, &mut cache, remote_path, Namespace::Type)?;
        let Some(ident) = remote_type.item()?.ident() else {
            return Err(Error::internal(format!(
                "resolve_remote_items: remote type without ident: {remote_type}"
            )));
        };
        return Err(
            Error::new(module_path.file_id(), path.span(), ExpectedRemoteType).context(
                remote_type.file_id(),
                ident.span(),
                "the remote type is declared here",
            ),
        );
    }

    ir.remote_type_paths = remote_type_paths;
    ir.unparsed_crates = unparsed_crates;
    Ok(())
}

/// Resolve the item that a remote type was declared for
fn resolve_original_item<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    remote_type: &RPath<'ir>,
) -> Result<RPath<'ir>> {
    let Some(ident) = remote_type.item()?.ident() else {
        return Err(Error::internal(format!(
            "resolve_original_item: remote type without ident: {remote_type}"
        )));
    };
    let mut module_path = remote_type.parent()?;
    let mut path = Path::from(ident);
    let mut paths_seen = HashSet::new();
    loop {
        // `NonUniffiType` skips the remote type, which has the same ident
        let original = module_path.resolve(ir, cache, &path, Namespace::NonUniffiType)?;
        // Follow type aliases for a plain path, those are the same item as their target.
        // `type Alias = Generic<T>` is not the same item as `Generic`.
        let target = match original.item()? {
            Item::Type(alias) => match &*alias.ty {
                syn::Type::Path(ty)
                    if ty.qself.is_none()
                        && ty.path.segments.iter().all(|seg| seg.arguments.is_none()) =>
                {
                    &ty.path
                }
                _ => return Ok(original),
            },
            _ => return Ok(original),
        };
        if !paths_seen.insert(original.path_string()) {
            return Err(Error::new(original.file_id(), target.span(), CycleDetected));
        }
        module_path = original.parent()?;
        path = target.clone();
    }
}
