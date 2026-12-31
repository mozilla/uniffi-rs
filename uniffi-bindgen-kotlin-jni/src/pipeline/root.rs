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
/// This function works to de-duplicate FFI functions by moving them into the shared package or a crate's package
/// and replacing them with a `TypeDefinition::External` item.
/// If multiple packages use the same `TypeDefinition` then this de-duplicates them.
fn dedupe_type_definitions(root: &mut Root, context: &Context) -> Result<()> {
    // Type definitions to add to `shared_ffi_package_type_definitions`
    let mut shared_type_definitions_to_add = vec![];
    // Type definitions to add to each package's type definitions
    let mut package_type_definitions_to_add: HashMap<String, Vec<TypeDefinition>> = HashMap::new();

    for package in root.packages.iter_mut() {
        let mut package_type_ids = HashSet::new();
        for type_def in package.type_definitions.iter_mut() {
            if type_def.is_external() {
                continue;
            }
            let type_node = type_def.type_node();
            let type_id = type_node.id;

            package_type_ids.insert(type_id);
            match dedupe_logic(&type_node.ty) {
                DedupeLogic::MoveToShared => {
                    let orig_type_def = mem::replace(
                        type_def,
                        TypeDefinition::External(ExternalType {
                            package_name: "uniffi".to_string(),
                            self_type: type_def.type_node().clone(),
                        }),
                    );
                    shared_type_definitions_to_add.push(orig_type_def);
                }
                DedupeLogic::MoveToPackage { namespace } => {
                    if namespace == package.crate_name {
                        continue;
                    }
                    let orig_type_def = mem::replace(
                        type_def,
                        TypeDefinition::External(ExternalType {
                            package_name: format!(
                                "{}.uniffi",
                                context.package_name_for_namespace(&namespace)?
                            ),
                            self_type: type_def.type_node().clone(),
                        }),
                    );
                    package_type_definitions_to_add
                        .entry(namespace)
                        .or_default()
                        .push(orig_type_def);
                }
                DedupeLogic::Ignore => (),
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

    add_deduped_type_definitions(
        &mut root.shared_ffi_package_type_definitions,
        shared_type_definitions_to_add,
    );
    for package in root.packages.iter_mut() {
        if let Some(to_add) = package_type_definitions_to_add.remove(&package.crate_name) {
            add_deduped_type_definitions(&mut package.type_definitions, to_add);
        }
    }
    if !package_type_definitions_to_add.is_empty() {
        bail!("UniFFI internal error: package_type_definitions_to_add not empty after dedupe_type_definitions\n{package_type_definitions_to_add:?}");
    }

    Ok(())
}

fn add_deduped_type_definitions(
    type_definitions: &mut Vec<TypeDefinition>,
    to_add: Vec<TypeDefinition>,
) {
    let mut existing: HashSet<_> = type_definitions
        .iter()
        .map(|type_def| type_def.type_node().id)
        .collect();
    for new_type_def in to_add {
        let type_id = new_type_def.type_node().id;
        if existing.contains(&type_id) {
            continue;
        }
        if let TypeDefinition::Map(map) = &new_type_def {
            // When we de-duplicate a map type, either the key or value type might be a builtin type
            // that we need to add an external type definition for
            for inner_type in [&map.key, &map.value] {
                if !existing.contains(&inner_type.id) {
                    type_definitions.push(TypeDefinition::External(ExternalType {
                        package_name: "uniffi".to_string(),
                        self_type: inner_type.clone(),
                    }));
                    existing.insert(inner_type.id);
                }
            }
        }

        type_definitions.push(new_type_def);
        existing.insert(type_id);
    }
}

/// De-duplication logic for a type
///
/// See `DESIGN.md` for details
enum DedupeLogic {
    /// Move FFI functions to the shared `uniffi` package
    MoveToShared,
    /// Move FFI functions to the `uniffi` package for a Rust crate
    MoveToPackage { namespace: String },
    /// Keep FFI functions duplicated
    Ignore,
}

fn dedupe_logic(ty: &Type) -> DedupeLogic {
    match ty {
        Type::UInt8
        | Type::Int8
        | Type::UInt16
        | Type::Int16
        | Type::UInt32
        | Type::Int32
        | Type::UInt64
        | Type::Int64
        | Type::Float32
        | Type::Float64
        | Type::Boolean
        | Type::String
        | Type::Bytes
        | Type::Timestamp
        | Type::Duration => DedupeLogic::MoveToShared,
        Type::Interface { namespace, .. }
        | Type::Record { namespace, .. }
        | Type::Enum { namespace, .. }
        | Type::CallbackInterface { namespace, .. }
        | Type::Custom { namespace, .. } => DedupeLogic::MoveToPackage {
            namespace: namespace.to_string(),
        },
        Type::Box { inner_type }
        | Type::Optional { inner_type }
        | Type::Sequence { inner_type }
        | Type::Set { inner_type } => dedupe_logic(inner_type),
        Type::Map {
            key_type,
            value_type,
        } => match (dedupe_logic(key_type), dedupe_logic(value_type)) {
            (DedupeLogic::MoveToShared, other) | (other, DedupeLogic::MoveToShared) => other,
            (
                DedupeLogic::MoveToPackage { namespace },
                DedupeLogic::MoveToPackage {
                    namespace: namespace2,
                },
            ) if namespace == namespace2 => DedupeLogic::MoveToPackage { namespace },
            _ => DedupeLogic::Ignore,
        },
    }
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
