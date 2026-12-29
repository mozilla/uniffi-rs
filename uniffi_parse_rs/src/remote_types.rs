/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::{BTreeSet, HashMap, HashSet};

use syn::{spanned::Spanned, Path};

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
                        Ok(remote_type) if remote_type.item()?.is_remote_type() => remote_type,
                        // The declaration can be in a UDL file, which isn't loaded yet.
                        // `check_use_remote_types` reports the paths that are wrong.
                        Ok(_) => continue,
                        Err(e) if e.is_not_found() => continue,
                        Err(e) => return Err(e),
                    }
                }
                item if item.is_remote_type() => module_path.append_child(item),
                _ => continue,
            };
            let original_path = original_path_string(ir, &mut cache, &remote_type)?;
            if let Some((crate_name, _)) = original_path.split_once("::") {
                unparsed_crates.insert(crate_name.to_string());
            }
            let mut remote_path = remote_type.syn_path();
            // This path is resolved from other modules
            remote_path.leading_colon = Some(Default::default());
            remote_type_paths.insert((module_path.crate_name()?, original_path), remote_path);
        }
    }

    ir.remote_type_paths = remote_type_paths;
    ir.unparsed_crates = unparsed_crates;
    Ok(())
}

/// Check that all `use_remote_type!` paths lead to a remote type declaration
///
/// This needs to run after adding the UDL metadata, since the declaration can be in a UDL file.
/// It runs before creating the metadata, where using the type fails with a less clear error.
pub fn check_use_remote_types<'ir>(ir: &'ir Ir, cache: &mut LookupCache<'ir>) -> Result<()> {
    let mut stack = Vec::from_iter(ir.metadata_crate_roots().map(|(path, _)| path));
    while let Some(module_path) = stack.pop() {
        for item in module_path.module()?.items.iter() {
            match item {
                Item::Module(_) => stack.push(module_path.append_child(item)),
                Item::UseRemoteType(path) => {
                    check_use_remote_type(ir, cache, &module_path, path)?;
                }
                _ => (),
            }
        }
    }
    Ok(())
}

fn check_use_remote_type<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    module_path: &RPath<'ir>,
    path: &Path,
) -> Result<()> {
    let error = Error::new(module_path.file_id(), path.span(), ExpectedRemoteType);
    let original_path = match module_path.resolve(ir, cache, path, Namespace::Type) {
        Ok(found) => match found.item()? {
            Item::Udl(_) => return Ok(()),
            item if item.is_remote_type() => return Ok(()),
            Item::NonUniffi(_, _) | Item::Type(_) => original_path_string(ir, cache, &found)?,
            _ => return Err(error),
        },
        Err(e) => match e.kind {
            NotFound(path) => path,
            _ => return Err(e),
        },
    };

    let first_segment = Path {
        leading_colon: path.leading_colon,
        segments: path.segments.iter().take(1).cloned().collect(),
    };
    let Ok(crate_path) = module_path.resolve(ir, cache, &first_segment, Namespace::Type) else {
        return Err(error);
    };
    // A `use` statement for the original item hides a UDL declaration with the same name
    let ident = &path.segments[path.segments.len() - 1].ident;
    let crate_root = crate_path.crate_root_module()?;
    if crate_root.lookup_udl_item(ident).is_some() {
        return Ok(());
    }
    // If the crate declares a remote type for this item, then show where
    let key = (crate_path.crate_name()?, original_path);
    let Some(remote_path) = ir.remote_type_paths.get(&key) else {
        return Err(error);
    };
    let remote_type = module_path.resolve(ir, cache, remote_path, Namespace::Type)?;
    let Some(span) = remote_type.item()?.declaration_span() else {
        return Err(error);
    };
    Err(error.context(
        remote_type.file_id(),
        span,
        "the remote type is declared here",
    ))
}

/// Path of the original item, or the path that wasn't found
///
/// These are the paths that [Ir::remote_type_paths] uses.
fn original_path_string<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    item_path: &RPath<'ir>,
) -> Result<String> {
    match resolve_original_item(ir, cache, item_path) {
        Ok(original) => Ok(original.path_string()),
        Err(e) => match e.kind {
            NotFound(path) => Ok(path),
            _ => Err(e),
        },
    }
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

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_use_remote_type_udl() {
        // The remote type is declared in UDL, next to a `use` statement for the original item
        let mut ir = Ir::new_for_test(&[
            "use_remote_type_lib",
            "use_remote_type_udl",
            "use_remote_type_udl2",
        ]);
        ir.lookup_root_module_mut("use_remote_type_udl")
            .unwrap()
            .add_udl_metadata([uniffi_meta::ObjectMetadata {
                module_path: "use_remote_type_udl".into(),
                name: "Item".into(),
                orig_name: None,
                remote: true,
                docstring: None,
                imp: uniffi_meta::ObjectImpl::Struct,
            }
            .into()]);
        ir.into_metadata_group_map().unwrap();
    }
}
