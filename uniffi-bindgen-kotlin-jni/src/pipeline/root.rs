/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::mem;

use uniffi_bindgen::pipeline::general::sort::sort_type_definitions_ignore_container_children;

use super::*;

pub fn map_root(mut input: general::Root, context: &Context) -> Result<Root> {
    let mut context = context.clone();

    // Re-sort the type definitions with sort_type_definitions_ignore_container_children.
    //
    // It allows us to handle recursive types when calculating FFI layouts, since:
    //   - box/vec/set have static FFI layouts, we don't care about the children
    //   - Rust requires that one field is a box/vec/set when types are recursive.
    //
    //  This must happen before the `update_from_root` call.
    for namespace in input.namespaces.values_mut() {
        namespace.type_definitions =
            sort_type_definitions_ignore_container_children(namespace.type_definitions.drain(..));
    }
    context.update_from_root(&input)?;

    let mut root = Root {
        cdylib: input.cdylib,
        shared_ffi_package_type_definitions: vec![],
        packages: Vec::from_iter(input.namespaces.map_node(&context)?.into_values()),
    };

    dedupe_type_definitions(&mut root, &context)?;
    Ok(root)
}

/// De-duplicate type definitions
///
/// This function works to de-duplicate FFI functions by moving them into a shared package
/// and replacing them with an `TypeDefinition::External` item.
/// If multiple packages use the same `TypeDefinition` then this de-duplicates them.
fn dedupe_type_definitions(root: &mut Root, context: &Context) -> Result<()> {
    // Maps type ID to type definitions to add to `shared_ffi_package_type_definitions`
    let mut shared_type_definitions_to_add = IndexMap::new();

    for package in root.packages.iter_mut() {
        let mut package_type_ids = HashSet::new();
        for type_def in package.type_definitions.iter_mut() {
            let type_node = type_def.type_node();
            let type_id = type_node.id;

            package_type_ids.insert(type_id);
            if !type_node.ty.has_user_type() {
                let orig_type_def = mem::replace(
                    type_def,
                    TypeDefinition::External(ExternalType {
                        package_name: "uniffi".to_string(),
                        self_type: type_def.type_node().clone(),
                    }),
                );
                shared_type_definitions_to_add.insert(type_id, orig_type_def);
            }
        }

        // Ensure we have a TypeDefinition::External for all builtin types.
        //
        // This is needed because the FFI code for complex types can depends on these.
        // For example `Option` depends on `readBoolean` and `writeBoolean`
        let builtin_types = context.builtin_types()?;
        builtin_types.visit(|type_node: &TypeNode| {
            if !package_type_ids.contains(&type_node.id) {
                package
                    .type_definitions
                    .push(TypeDefinition::External(ExternalType {
                        package_name: "uniffi".to_string(),
                        self_type: type_node.clone(),
                    }));
            }
        });
    }

    // Add de-duped type definitions
    root.shared_ffi_package_type_definitions
        .extend(shared_type_definitions_to_add.into_values());

    Ok(())
}

impl Root {
    pub fn cdylib_name(&self) -> Result<String> {
        let config_names: IndexSet<_> = self
            .packages
            .iter()
            .filter_map(|p| p.config.cdylib_name.as_deref())
            .collect();
        Ok(match config_names.len() {
            0 => match &self.cdylib {
                Some(name) => name.to_string(),
                None => bail!("Unknown cdylib name.  Use `src:[crate_name]` to generate bindings or set it in a `uniffi.toml` config"),
            }
            1 => config_names.into_iter().next().unwrap().to_string(),
            _ => bail!("Conflicting cdylib names in `uniffi.toml` files: {:?}", Vec::from_iter(config_names)),
        })
    }

    pub fn loader_function(&self) -> Result<Option<String>> {
        let config_functions: IndexSet<_> = self
            .packages
            .iter()
            .filter_map(|p| p.config.loader_function.as_deref())
            .collect();
        Ok(match config_functions.len() {
            0 => None,
            1 => Some(config_functions.into_iter().next().unwrap().to_string()),
            _ => bail!(
                "Conflicting loader functions in `uniffi.toml` files: {:?}",
                Vec::from_iter(config_functions)
            ),
        })
    }

    pub fn unique_type_definitions(&self) -> impl Iterator<Item = &TypeDefinition> {
        let mut seen = HashSet::new();
        self.shared_ffi_package_type_definitions
            .iter()
            .chain(self.packages.iter().flat_map(|p| &p.type_definitions))
            // Skip external types since we want to generate type definitions for the original
            // and external type definitions share the same type ID with the originals.
            .filter(|type_def| !type_def.is_external())
            .filter(move |type_def| seen.insert(type_def.type_node().id))
    }

    pub fn cached_static_method_vars(&self) -> impl IntoIterator<Item = String> + '_ {
        let always_present = ["UNIFFI_CONTINUATION_RESUME".into()];
        let lift_kt_from_rust_vars = self
            .shared_ffi_package_type_definitions
            .iter()
            .map(TypeDefinition::type_node)
            .filter(|type_node| type_node.rust_calls_lift_kt)
            .map(TypeNode::lift_kt_from_rust_var);

        always_present.into_iter().chain(lift_kt_from_rust_vars)
    }

    pub fn classes(&self) -> impl Iterator<Item = &Class> {
        self.packages.iter().flat_map(Package::classes)
    }

    pub fn boxes(&self) -> impl Iterator<Item = &BoxedType> {
        self.packages.iter().flat_map(Package::boxes)
    }

    pub fn java_8_compatible(&self) -> bool {
        // Try to merge the different config values as best we can.
        //
        // Maybe we can leverage https://github.com/mozilla/uniffi-rs/issues/2866 to improve this
        self.packages.iter().any(|p| p.config.java_8_compatible)
    }

    pub fn enable_android_cleaner(&self) -> bool {
        // Try to merge the different config values as best we can.
        //
        // Maybe we can leverage https://github.com/mozilla/uniffi-rs/issues/2866 to improve this
        self.packages.iter().any(|p| p.config.android_cleaner())
    }
}
