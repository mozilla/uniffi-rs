/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use syn::TypePath;

use crate::{
    paths::LookupCache, types, BuiltinItem, GenericArgs, Ir, IrChanges, Item, Namespace, RPath,
    Result, VisitUnresolvedItem,
};

pub fn resolve_trait_items(ir: &mut Ir) -> Result<()> {
    let mut changes = IrChanges::default();
    let mut cache = LookupCache::default();
    ir.try_visit_unresolved_items(|_, _, path, unresolved| {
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
                    Ok(items) if !items.is_empty() => {
                        for (module_id, item) in items {
                            changes.add(module_id, item);
                        }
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

/// Resolve a `From<UnexpectedUniFFICallbackError>` impl
///
/// Returns the items to add, each with the id of its module.
fn resolve_from_impl<'ir>(
    ir: &'ir Ir,
    cache: &mut LookupCache<'ir>,
    module_path: &RPath<'ir>,
    path: &syn::Path,
    self_type: &syn::Type,
) -> Result<Vec<(usize, Item)>> {
    let generics = GenericArgs::new(module_path.file_id(), path)?;
    let generic_ty = generics.resolve1(ir, cache, module_path)?;
    if generic_ty != types::Type::UnexpectedUniFFICallbackError {
        return Ok(vec![]);
    }
    if let Ok(ty) = module_path.resolve_uniffi_meta_type(ir, cache, self_type, None) {
        let item = Item::FromUnexpectedUniffiCallbackError(ty);
        return Ok(vec![(module_path.module()?.id, item)]);
    }
    // Not a UniFFI type in this crate, but other crates can declare remote types for it.
    // The orphan rule only allows the impl here, so add an item next to each remote type.
    let syn::Type::Path(self_type) = self_type else {
        return Ok(vec![]);
    };
    let original = module_path.resolve(ir, cache, &self_type.path, Namespace::Type)?;
    let Item::NonUniffi(_, _) = original.item()? else {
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
            let module = module_path
                .resolve(ir, cache, remote_path, Namespace::Type)?
                .module()?;
            Ok((module.id, Item::FromUnexpectedUniffiCallbackError(ty)))
        })
        .collect()
}

#[cfg(test)]
mod test {
    use uniffi_meta::FromUnexpectedCallbackErrorImplMetadata;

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
