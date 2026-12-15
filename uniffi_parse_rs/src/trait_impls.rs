/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use syn::TypePath;
use uniffi_meta::FromUnexpectedCallbackErrorImplMetadata;

use crate::{
    paths::LookupCache, types, BuiltinItem, GenericArgs, Ir, IrChanges, Item, Namespace, RPath,
    Result, VisitUnresolvedItem,
};

pub fn resolve_trait_items(ir: &mut Ir) -> Result<()> {
    let mut changes = IrChanges::default();
    let mut cache = LookupCache::default();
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
                    Ok(Some(i)) => {
                        changes.add(module.id, i);
                        Ok(VisitUnresolvedItem::Remove)
                    }
                    _ => Ok(VisitUnresolvedItem::Keep),
                }
            }
            _ => Ok(VisitUnresolvedItem::Keep),
        }
    })?;
    changes.apply(ir)?;
    Ok(())
}

fn resolve_from_impl<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    module_path: &RPath<'ir>,
    path: &syn::Path,
    self_type: &syn::Type,
) -> Result<Option<Item>> {
    let generics = GenericArgs::new(module_path.file_id(), path)?;
    let generic_ty = generics.resolve1(ir, cache, module_path)?;
    if generic_ty != types::Type::UnexpectedUniFFICallbackError {
        return Ok(None);
    }
    Ok(Some(Item::FromUnexpectedUniffiCallbackError(
        self_type.clone(),
    )))
}

/// Create metadata for a `From<UnexpectedUniFFICallbackError>` impl
///
/// The orphan rule only allows this impl in the crate that defines the type.
/// If other crates declare remote types for it, then the impl is for those remote types.
/// This waits until the metadata is created, since parsing more crates can find more remote types.
pub fn from_impl_metadata<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    module_path: &RPath<'ir>,
    self_type: &syn::Type,
) -> Result<Vec<FromUnexpectedCallbackErrorImplMetadata>> {
    if let Ok(ty) = module_path.resolve_uniffi_meta_type(ir, cache, self_type, None) {
        return Ok(vec![FromUnexpectedCallbackErrorImplMetadata { ty }]);
    }
    // Not a UniFFI type, look for remote types. There's no metadata if there aren't any.
    let syn::Type::Path(self_type) = self_type else {
        return Ok(vec![]);
    };
    let Ok(original) = module_path.resolve(ir, cache, &self_type.path, Namespace::Type) else {
        return Ok(vec![]);
    };
    let original_path = original.path_string();
    ir.remote_type_paths
        .iter()
        .filter(|((_, path), _)| *path == original_path)
        .map(|(_, remote_path)| {
            let remote_type = syn::Type::Path(TypePath {
                qself: None,
                path: remote_path.clone(),
            });
            let ty = module_path.resolve_uniffi_meta_type(ir, cache, &remote_type, None)?;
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
        assert!(metadata_group_map["remote_types2"]
            .items
            .contains(&from_impl.into()));
    }
}
