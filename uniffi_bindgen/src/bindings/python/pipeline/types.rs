/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use super::*;

pub fn map_type(mut ty: Type, _: &Context) -> Result<Type> {
    rename_type(&mut ty);
    Ok(ty)
}

fn rename_type(ty: &mut Type) {
    match ty {
        Type::Enum { name, .. }
        | Type::Record { name, .. }
        | Type::Interface { name, .. }
        | Type::CallbackInterface { name, .. }
        | Type::Custom { name, .. } => {
            *name = names::type_name(name);
        }
        Type::Optional { inner_type }
        | Type::Sequence { inner_type }
        | Type::Box { inner_type } => {
            rename_type(inner_type);
        }
        Type::Map {
            key_type,
            value_type,
        } => {
            rename_type(key_type);
            rename_type(value_type);
        }
        _ => (),
    }
}

pub fn map_return_type(return_type: general::ReturnType, context: &Context) -> Result<ReturnType> {
    Ok(match return_type.ty {
        Some(ty) => {
            let ty = ty.map_node(context)?;
            ReturnType {
                type_name: ty.type_name.clone(),
                ty: Some(ty),
            }
        }
        None => ReturnType {
            ty: None,
            type_name: "None".to_string(),
        },
    })
}

pub fn type_name(ty: &Type, context: &Context) -> Result<String> {
    Ok(match ty {
        Type::Boolean => "_uniffi_builtins.bool".to_string(),
        Type::String => "_uniffi_builtins.str".to_string(),
        Type::Bytes => "_uniffi_builtins.bytes".to_string(),
        Type::Int8
        | Type::Int16
        | Type::Int32
        | Type::Int64
        | Type::UInt8
        | Type::UInt16
        | Type::UInt32
        | Type::UInt64 => "_uniffi_builtins.int".to_string(),
        Type::Duration => "Duration".to_string(),
        Type::Timestamp => "Timestamp".to_string(),
        Type::Float32 | Type::Float64 => "_uniffi_builtins.float".to_string(),
        Type::Interface {
            namespace, name, ..
        }
        | Type::Record {
            namespace, name, ..
        }
        | Type::Enum {
            namespace, name, ..
        }
        | Type::CallbackInterface {
            namespace, name, ..
        }
        | Type::Custom {
            namespace, name, ..
        } => {
            let type_name = names::type_name(name);
            match context.external_package_name(namespace)? {
                None => type_name.clone(),
                Some(package) => format!("{package}.{type_name}"),
            }
        }
        Type::Optional { inner_type } => {
            format!("typing.Optional[{}]", type_name(inner_type, context)?)
        }
        Type::Sequence { inner_type } => {
            format!("typing.List[{}]", type_name(inner_type, context)?)
        }
        Type::Map {
            key_type,
            value_type,
        } => format!(
            "_uniffi_builtins.dict[{}, {}]",
            type_name(key_type, context)?,
            type_name(value_type, context)?
        ),
        Type::Box { inner_type } => type_name(inner_type, context)?,
        Type::Set { inner_type } => {
            format!("typing.Set[{}]", type_name(inner_type, context)?)
        }
    })
}

/// Like `type_name`, but wraps recursive enum and record type names in Python
/// string quotes so they work as forward-reference annotations inside a class
/// body (needed for Python < 3.10 which evaluates annotations eagerly).
pub fn type_annotation(ty: &Type, context: &Context) -> Result<String> {
    match ty {
        Type::Enum { name, .. } | Type::Record { name, .. } if context.is_recursive(name) => {
            Ok(format!("\"{}\"", type_name(ty, context)?))
        }
        Type::Optional { inner_type } => Ok(format!(
            "typing.Optional[{}]",
            type_annotation(inner_type, context)?
        )),
        Type::Sequence { inner_type } => Ok(format!(
            "typing.List[{}]",
            type_annotation(inner_type, context)?
        )),
        Type::Map {
            key_type,
            value_type,
        } => Ok(format!(
            "_uniffi_builtins.dict[{}, {}]",
            type_annotation(key_type, context)?,
            type_annotation(value_type, context)?
        )),
        Type::Set { inner_type } => Ok(format!(
            "typing.Set[{}]",
            type_annotation(inner_type, context)?
        )),
        _ => type_name(ty, context),
    }
}

pub fn ffi_converter_name(ty: &general::TypeNode, context: &Context) -> Result<String> {
    let ext_package = match ty.ty.namespace() {
        Some(namespace) => context.external_package_name(namespace)?,
        _ => None,
    };
    Ok(match ext_package {
        Some(package) => format!("{package}._UniffiFfiConverter{}", ty.canonical_name),
        None => format!("_UniffiFfiConverter{}", ty.canonical_name),
    })
}
