/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::HashSet;

use syn::TypePath;
use uniffi_meta::FromUnexpectedCallbackErrorImplMetadata;

use crate::{
    paths::LookupCache, types, BuiltinItem, GenericArgs, Ir, IrChanges, Item, Namespace, RPath,
    Result, VisitUnresolvedItem,
};

pub fn resolve_trait_items(ir: &mut Ir) -> Result<()> {
    let mut changes = IrChanges::default();
    let mut cache = LookupCache::default();
    let mut remote_from_impls = HashSet::new();
    ir.try_visit_unresolved_items(|_, module, path, unresolved| {
        let syn::Item::Impl(trait_impl) = unresolved else {
            return Ok(VisitUnresolvedItem::Keep);
        };

        let Some((_, trait_path, _)) = &trait_impl.trait_ else {
            return Ok(VisitUnresolvedItem::Keep);
        };
        let trait_item = match path.resolve(ir, &mut cache, trait_path, Namespace::Type) {
            Ok(rpath) => rpath.item()?,
            Err(_) => return Ok(VisitUnresolvedItem::Keep),
        };

        match trait_item {
            Item::Builtin(BuiltinItem::From) => {
                match resolve_from_impl(ir, &mut cache, path, trait_path, &trait_impl.self_ty) {
                    Ok(Some(FromImpl::Uniffi(ty))) => {
                        changes.add(module.id, Item::FromUnexpectedUniffiCallbackError(ty));
                        Ok(VisitUnresolvedItem::Remove)
                    }
                    Ok(Some(FromImpl::NonUniffi(original_path))) => {
                        remote_from_impls.insert(original_path);
                        Ok(VisitUnresolvedItem::Remove)
                    }
                    _ => Ok(VisitUnresolvedItem::Keep),
                }
            }
            _ => Ok(VisitUnresolvedItem::Keep),
        }
    })?;
    changes.apply(ir)?;
    ir.remote_from_impls.extend(remote_from_impls);
    Ok(())
}

/// A `From<UnexpectedUniFFICallbackError>` impl
enum FromImpl {
    /// For a UniFFI type
    Uniffi(uniffi_meta::Type),
    /// For a non-UniFFI item, with its path. See [Ir::remote_from_impls].
    NonUniffi(String),
}

fn resolve_from_impl<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    module_path: &RPath<'ir>,
    path: &syn::Path,
    self_type: &syn::Type,
) -> Result<Option<FromImpl>> {
    let generics = GenericArgs::new(module_path.file_id(), path)?;
    let generic_ty = generics.resolve1(ir, cache, module_path)?;
    if generic_ty != types::Type::UnexpectedUniFFICallbackError {
        return Ok(None);
    }
    if let Ok(ty) = module_path.resolve_uniffi_meta_type(ir, cache, self_type, None) {
        return Ok(Some(FromImpl::Uniffi(ty)));
    }
    // Not a UniFFI type in this crate, but other crates can declare remote types for it
    let syn::Type::Path(self_type) = self_type else {
        return Ok(None);
    };
    let original = module_path.resolve(ir, cache, &self_type.path, Namespace::Type)?;
    match original.item()? {
        Item::NonUniffi(_, _) => Ok(Some(FromImpl::NonUniffi(original.path_string()))),
        _ => Ok(None),
    }
}

/// Create metadata for the `From<UnexpectedUniFFICallbackError>` impls of a crate's remote types
///
/// The orphan rule only allows this impl in the crate that defines the original item,
/// so we look it up from the crate that declares the remote type.
pub fn remote_from_impl_metadata<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    crate_path: &RPath<'ir>,
) -> Result<Vec<FromUnexpectedCallbackErrorImplMetadata>> {
    let crate_name = crate_path.crate_name()?;
    ir.remote_type_paths
        .iter()
        .filter(|((name, original_path), _)| {
            *name == crate_name && ir.remote_from_impls.contains(original_path)
        })
        .map(|(_, remote_path)| {
            let remote_type = syn::Type::Path(TypePath {
                qself: None,
                path: remote_path.clone(),
            });
            let ty = crate_path.resolve_uniffi_meta_type(ir, cache, &remote_type, None)?;
            Ok(FromUnexpectedCallbackErrorImplMetadata { ty })
        })
        .collect()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_from_impl_for_remote_type() {
        let ir = Ir::new_for_test(&["remote_types", "remote_types2"]);
        let metadata_group_map = ir.into_metadata_group_map().unwrap();
        // `remote_types2` has the impl, `remote_types` declares the remote type
        let from_impl = FromUnexpectedCallbackErrorImplMetadata {
            ty: uniffi_meta::Type::Enum {
                module_path: "remote_types::parsed".into(),
                name: "CallbackError".into(),
            },
        };
        assert!(metadata_group_map["remote_types"]
            .items
            .contains(&from_impl.into()));
    }
}
