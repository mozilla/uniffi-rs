/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::{HashMap, HashSet};

use super::*;

#[derive(Debug)]
struct FrozenTypeDef {
    name: String,
    kind: FrozenTypeKind,
}

#[derive(Debug)]
enum FrozenTypeKind {
    Record {
        fields: Vec<FrozenField>,
    },
    Enum {
        is_flat: bool,
        is_error: bool,
        variants: Vec<FrozenVariant>,
    },
}

#[derive(Debug)]
struct FrozenVariant {
    name: String,
    fields: Vec<FrozenField>,
}

#[derive(Debug)]
struct FrozenField {
    name: String,
    ty: Type,
}

pub fn validate_namespace(namespace: &general::Namespace, config: &PythonConfig) -> Result<()> {
    if config.frozen.is_empty() {
        return Ok(());
    }
    let type_defs = namespace
        .type_definitions
        .iter()
        .filter_map(frozen_type_def)
        .collect::<Vec<_>>();
    validate_type_defs(&type_defs, &config.frozen, &namespace.name)
}

fn frozen_type_def(type_def: &general::TypeDefinition) -> Option<FrozenTypeDef> {
    match type_def {
        general::TypeDefinition::Record(record) => Some(FrozenTypeDef {
            name: record.orig_name.clone(),
            kind: FrozenTypeKind::Record {
                fields: record.fields.iter().map(frozen_field).collect(),
            },
        }),
        general::TypeDefinition::Enum(enum_) => Some(FrozenTypeDef {
            name: enum_.orig_name.clone(),
            kind: FrozenTypeKind::Enum {
                is_flat: enum_.is_flat,
                is_error: enum_.shape.is_error() || enum_.self_type.is_used_as_error,
                variants: enum_
                    .variants
                    .iter()
                    .map(|variant| FrozenVariant {
                        name: variant.orig_name.clone(),
                        fields: variant.fields.iter().map(frozen_field).collect(),
                    })
                    .collect(),
            },
        }),
        _ => None,
    }
}

fn frozen_field(field: &general::Field) -> FrozenField {
    FrozenField {
        name: field.orig_name.clone(),
        ty: field.ty.ty.clone(),
    }
}

fn validate_type_defs(
    type_defs: &[FrozenTypeDef],
    frozen_names: &[String],
    namespace: &str,
) -> Result<()> {
    let frozen = frozen_names
        .iter()
        .map(String::as_str)
        .collect::<HashSet<_>>();
    let type_defs_by_name = type_defs
        .iter()
        .map(|type_def| (type_def.name.as_str(), type_def))
        .collect::<HashMap<_, _>>();

    for type_def in type_defs {
        if !frozen.contains(type_def.name.as_str()) {
            continue;
        }
        match &type_def.kind {
            FrozenTypeKind::Record { fields } => {
                for field in fields {
                    validate_field(
                        &type_def.name,
                        None,
                        field,
                        namespace,
                        &type_defs_by_name,
                        &frozen,
                    )?;
                }
            }
            FrozenTypeKind::Enum {
                is_flat,
                is_error,
                variants,
            } => {
                if *is_flat || *is_error {
                    continue;
                }
                for variant in variants {
                    for field in &variant.fields {
                        validate_field(
                            &type_def.name,
                            Some(&variant.name),
                            field,
                            namespace,
                            &type_defs_by_name,
                            &frozen,
                        )?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn validate_field(
    type_name: &str,
    variant_name: Option<&str>,
    field: &FrozenField,
    namespace: &str,
    type_defs_by_name: &HashMap<&str, &FrozenTypeDef>,
    frozen: &HashSet<&str>,
) -> Result<()> {
    if let Err(reason) = check_type(&field.ty, namespace, type_defs_by_name, frozen) {
        let variant = variant_name
            .map(|name| format!(" variant `{name}`"))
            .unwrap_or_default();
        bail!(
            "invalid frozen type `{type_name}`{variant}: field `{}` is not hashable: {reason}",
            field.name
        );
    }
    Ok(())
}

fn check_type(
    ty: &Type,
    namespace: &str,
    type_defs_by_name: &HashMap<&str, &FrozenTypeDef>,
    frozen: &HashSet<&str>,
) -> std::result::Result<(), String> {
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
        | Type::Duration => Ok(()),
        Type::Sequence { .. } => Err("sequence types are not hashable".to_string()),
        Type::Map { .. } => Err("map types are not hashable".to_string()),
        Type::Set { .. } => Err("set types are not hashable".to_string()),
        Type::Optional { inner_type } | Type::Box { inner_type } => {
            check_type(inner_type, namespace, type_defs_by_name, frozen)
        }
        Type::Interface { .. } | Type::CallbackInterface { .. } | Type::Custom { .. } => Ok(()),
        Type::Record {
            namespace: type_namespace,
            orig_name,
            ..
        } => {
            if type_namespace != namespace || frozen.contains(orig_name.as_str()) {
                return Ok(());
            }
            Err(format!("record `{orig_name}` is not frozen"))
        }
        Type::Enum {
            namespace: type_namespace,
            orig_name,
            ..
        } => {
            if type_namespace != namespace || frozen.contains(orig_name.as_str()) {
                return Ok(());
            }
            match type_defs_by_name.get(orig_name.as_str()) {
                Some(FrozenTypeDef {
                    kind:
                        FrozenTypeKind::Enum {
                            is_flat, is_error, ..
                        },
                    ..
                }) if *is_flat || *is_error => Ok(()),
                _ => Err(format!("fielded enum `{orig_name}` is not frozen")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, ty: Type) -> FrozenField {
        FrozenField {
            name: name.to_string(),
            ty,
        }
    }

    fn record_def(name: &str, fields: Vec<FrozenField>) -> FrozenTypeDef {
        FrozenTypeDef {
            name: name.to_string(),
            kind: FrozenTypeKind::Record { fields },
        }
    }

    fn enum_def(
        name: &str,
        is_flat: bool,
        is_error: bool,
        fields: Vec<FrozenField>,
    ) -> FrozenTypeDef {
        FrozenTypeDef {
            name: name.to_string(),
            kind: FrozenTypeKind::Enum {
                is_flat,
                is_error,
                variants: vec![FrozenVariant {
                    name: "Variant".to_string(),
                    fields,
                }],
            },
        }
    }

    fn record_ty(name: &str) -> Type {
        Type::Record {
            namespace: "test".to_string(),
            name: name.to_string(),
            orig_name: name.to_string(),
        }
    }

    fn enum_ty(name: &str) -> Type {
        Type::Enum {
            namespace: "test".to_string(),
            name: name.to_string(),
            orig_name: name.to_string(),
        }
    }

    fn frozen_names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn validate(type_defs: &[FrozenTypeDef], frozen: &[&str]) -> Result<()> {
        validate_type_defs(type_defs, &frozen_names(frozen), "test")
    }

    #[test]
    fn accepts_hashable_frozen_fields() {
        let type_defs = vec![
            record_def(
                "Frozen",
                vec![
                    field("int", Type::Int32),
                    field("string", Type::String),
                    field("bytes", Type::Bytes),
                    field(
                        "object",
                        Type::Interface {
                            namespace: "test".to_string(),
                            name: "Object".to_string(),
                            orig_name: "Object".to_string(),
                            imp: ObjectImpl::Struct,
                        },
                    ),
                    field(
                        "custom",
                        Type::Custom {
                            namespace: "test".to_string(),
                            name: "Custom".to_string(),
                            orig_name: "Custom".to_string(),
                            builtin: Box::new(Type::Sequence {
                                inner_type: Box::new(Type::Int32),
                            }),
                        },
                    ),
                    field(
                        "external",
                        Type::Record {
                            namespace: "external".to_string(),
                            name: "External".to_string(),
                            orig_name: "External".to_string(),
                        },
                    ),
                    field(
                        "optional_flat_enum",
                        Type::Optional {
                            inner_type: Box::new(enum_ty("Flat")),
                        },
                    ),
                ],
            ),
            enum_def("Flat", true, false, vec![]),
        ];

        validate(&type_defs, &["Frozen"]).unwrap();
    }

    #[test]
    fn accepts_nested_frozen_types_and_recursive_types() {
        let type_defs = vec![
            record_def(
                "Outer",
                vec![field(
                    "inner",
                    Type::Optional {
                        inner_type: Box::new(record_ty("Inner")),
                    },
                )],
            ),
            record_def(
                "Inner",
                vec![field(
                    "outer",
                    Type::Optional {
                        inner_type: Box::new(record_ty("Outer")),
                    },
                )],
            ),
        ];

        validate(&type_defs, &["Outer", "Inner"]).unwrap();
    }

    #[test]
    fn accepts_error_types_without_structural_hashing() {
        let type_defs = vec![
            enum_def(
                "Frozen",
                false,
                false,
                vec![field("error", enum_ty("ErrorType"))],
            ),
            enum_def(
                "ErrorType",
                false,
                true,
                vec![field(
                    "items",
                    Type::Sequence {
                        inner_type: Box::new(Type::Int32),
                    },
                )],
            ),
        ];

        validate(&type_defs, &["Frozen"]).unwrap();
        validate(&type_defs, &["Frozen", "ErrorType"]).unwrap();
    }

    #[test]
    fn rejects_sequence_fields() {
        let type_defs = vec![record_def(
            "Frozen",
            vec![field(
                "items",
                Type::Sequence {
                    inner_type: Box::new(Type::Int32),
                },
            )],
        )];

        let err = validate(&type_defs, &["Frozen"]).unwrap_err();
        assert!(err.to_string().contains("type `Frozen`"), "{err}");
        assert!(err.to_string().contains("field `items`"), "{err}");
        assert!(err.to_string().contains("sequence"), "{err}");
    }

    #[test]
    fn rejects_unhashable_fields_inside_nested_frozen_types() {
        let type_defs = vec![
            record_def("Outer", vec![field("inner", record_ty("Inner"))]),
            record_def(
                "Inner",
                vec![field(
                    "items",
                    Type::Sequence {
                        inner_type: Box::new(Type::Int32),
                    },
                )],
            ),
        ];

        let err = validate(&type_defs, &["Outer", "Inner"]).unwrap_err();
        assert!(err.to_string().contains("type `Inner`"), "{err}");
        assert!(err.to_string().contains("field `items`"), "{err}");
    }

    #[test]
    fn rejects_nested_maps_and_sets() {
        for (name, ty, expected) in [
            (
                "map",
                Type::Optional {
                    inner_type: Box::new(Type::Map {
                        key_type: Box::new(Type::String),
                        value_type: Box::new(Type::String),
                    }),
                },
                "map types",
            ),
            (
                "set",
                Type::Box {
                    inner_type: Box::new(Type::Set {
                        inner_type: Box::new(Type::String),
                    }),
                },
                "set types",
            ),
        ] {
            let type_defs = vec![record_def("Frozen", vec![field(name, ty)])];
            let err = validate(&type_defs, &["Frozen"]).unwrap_err();
            assert!(err.to_string().contains(expected), "{err}");
        }
    }

    #[test]
    fn rejects_non_frozen_records_and_fielded_enums_through_nesting() {
        let type_defs = vec![
            record_def(
                "FrozenRecord",
                vec![field(
                    "inner",
                    Type::Optional {
                        inner_type: Box::new(record_ty("Inner")),
                    },
                )],
            ),
            record_def("Inner", vec![field("value", Type::Int32)]),
            enum_def(
                "FrozenEnum",
                false,
                false,
                vec![field("inner", enum_ty("InnerEnum"))],
            ),
            enum_def("InnerEnum", false, false, vec![field("value", Type::Int32)]),
        ];

        let err = validate(&type_defs, &["FrozenRecord"]).unwrap_err();
        assert!(
            err.to_string().contains("record `Inner` is not frozen"),
            "{err}"
        );

        let err = validate(&type_defs, &["FrozenEnum"]).unwrap_err();
        assert!(err.to_string().contains("type `FrozenEnum`"), "{err}");
        assert!(err.to_string().contains("variant `Variant`"), "{err}");
        assert!(err.to_string().contains("field `inner`"), "{err}");
        assert!(
            err.to_string()
                .contains("fielded enum `InnerEnum` is not frozen"),
            "{err}"
        );
    }

    fn initial_field(name: &str, ty: Type) -> initial::Field {
        initial::Field {
            name: name.to_string(),
            orig_name: name.to_string(),
            ty,
            default: None,
            docstring: None,
        }
    }

    fn initial_record(name: &str, fields: Vec<initial::Field>) -> initial::TypeDefinition {
        initial::TypeDefinition::Record(initial::Record {
            constructors: vec![],
            methods: vec![],
            uniffi_traits: vec![],
            module_path: "test".to_string(),
            name: name.to_string(),
            orig_name: name.to_string(),
            fields,
            docstring: None,
        })
    }

    fn initial_error_enum(name: &str, fields: Vec<initial::Field>) -> initial::TypeDefinition {
        initial::TypeDefinition::Enum(initial::Enum {
            constructors: vec![],
            methods: vec![],
            uniffi_traits: vec![],
            module_path: "test".to_string(),
            name: name.to_string(),
            orig_name: name.to_string(),
            shape: EnumShape::Error { flat: false },
            variants: vec![initial::Variant {
                name: "Variant".to_string(),
                orig_name: "Variant".to_string(),
                discr: None,
                fields,
                docstring: None,
            }],
            discr_type: None,
            non_exhaustive: false,
            docstring: None,
        })
    }

    fn pipeline_input(
        type_definitions: Vec<initial::TypeDefinition>,
        frozen: &[&str],
    ) -> initial::Root {
        let frozen = frozen
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let config_toml = format!("[bindings.python]\nfrozen = [{frozen}]\n");
        initial::Root {
            namespaces: IndexMap::from([(
                "test".to_string(),
                initial::Namespace {
                    name: "test".to_string(),
                    crate_name: "test".to_string(),
                    config_toml: Some(config_toml),
                    docstring: None,
                    functions: vec![],
                    type_definitions,
                },
            )]),
            cdylib: None,
            from_unexpected_callback_error_impls: vec![],
            checksum_mode: ChecksumMode::Skip,
        }
    }

    #[test]
    fn bindgen_accepts_valid_frozen_type() {
        let root = pipeline_input(
            vec![initial_record(
                "Frozen",
                vec![initial_field("value", Type::Int32)],
            )],
            &["Frozen"],
        );

        pipeline().execute(root).unwrap();
    }

    #[test]
    fn bindgen_exempts_error_types() {
        let root = pipeline_input(
            vec![initial_error_enum(
                "FrozenError",
                vec![initial_field(
                    "items",
                    Type::Sequence {
                        inner_type: Box::new(Type::Int32),
                    },
                )],
            )],
            &["FrozenError"],
        );

        pipeline().execute(root).unwrap();
    }

    #[test]
    fn bindgen_rejects_unhashable_frozen_type() {
        let root = pipeline_input(
            vec![initial_record(
                "Frozen",
                vec![initial_field(
                    "items",
                    Type::Sequence {
                        inner_type: Box::new(Type::Int32),
                    },
                )],
            )],
            &["Frozen"],
        );

        let err = pipeline().execute(root).unwrap_err();
        let err = format!("{err:?}");
        assert!(err.contains("type `Frozen`"), "{err}");
        assert!(err.contains("field `items`"), "{err}");
        assert!(err.contains("sequence"), "{err}");
    }
}
