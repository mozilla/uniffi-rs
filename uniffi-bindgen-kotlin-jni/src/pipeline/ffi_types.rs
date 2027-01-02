/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use anyhow::Context;

use super::*;

/// Standard mappings Type -> FFI types
///
/// The standard mapping is implemented for types where we know the mapping beforehand,
/// without needing to look at the type definitions.
pub fn standard_ffi_type_mapping(ty: &Type) -> Option<Vec<FfiType>> {
    match ty {
        Type::Int8 => Some(vec![FfiType::Int8]),
        Type::Int16 => Some(vec![FfiType::Int16]),
        Type::Int32 => Some(vec![FfiType::Int32]),
        Type::Int64 => Some(vec![FfiType::Int64]),
        Type::UInt8 => Some(vec![FfiType::Int8]),
        Type::UInt16 => Some(vec![FfiType::Int16]),
        Type::UInt32 => Some(vec![FfiType::Int32]),
        Type::UInt64 => Some(vec![FfiType::Int64]),
        Type::Float32 => Some(vec![FfiType::Float32]),
        Type::Float64 => Some(vec![FfiType::Float64]),
        Type::Boolean => Some(vec![FfiType::Boolean]),
        Type::String => Some(vec![FfiType::String]),
        // 64-bit seconds, 32-bit nanoseconds
        Type::Duration | Type::Timestamp => Some(vec![FfiType::Int64, FfiType::Int32]),
        Type::Bytes => Some(vec![FfiType::ByteArray]),
        Type::Sequence { inner_type } => match &**inner_type {
            Type::Int8 | Type::UInt8 => Some(vec![FfiType::ByteArray]),
            Type::Int16 | Type::UInt16 => Some(vec![FfiType::ShortArray]),
            Type::Int32 | Type::UInt32 => Some(vec![FfiType::IntArray]),
            Type::Int64 | Type::UInt64 => Some(vec![FfiType::LongArray]),
            Type::Float32 => Some(vec![FfiType::FloatArray]),
            Type::Float64 => Some(vec![FfiType::DoubleArray]),
            _ => Some(vec![FfiType::ByteBuffer]),
        },
        Type::Map { .. } | Type::Set { .. } => Some(vec![FfiType::ByteBuffer]),
        // Interfaces are passed as 64-bit handle
        Type::Interface { .. } | Type::CallbackInterface { .. } => Some(vec![FfiType::Int64]),
        // Boxes are also passed as a 64-bit handle
        Type::Box { .. } => Some(vec![FfiType::Int64]),
        Type::Optional { inner_type } => match &**inner_type {
            // Ints with less than 64-bits get promoted to an `i64`
            // with `i64::MAX` as the None value.
            Type::UInt8 => Some(vec![FfiType::Int64]),
            Type::Int8 => Some(vec![FfiType::Int64]),
            Type::UInt16 => Some(vec![FfiType::Int64]),
            Type::Int16 => Some(vec![FfiType::Int64]),
            Type::UInt32 => Some(vec![FfiType::Int64]),
            Type::Int32 => Some(vec![FfiType::Int64]),
            Type::Boolean => Some(vec![FfiType::Int64]),
            // Floats use a special-cased NaN value for None
            Type::Float32 => Some(vec![FfiType::Int32]),
            Type::Float64 => Some(vec![FfiType::Int64]),
            // Strings/arrays can use `null` as None
            Type::String => Some(vec![FfiType::String]),
            Type::Sequence { inner_type } => match &**inner_type {
                Type::Bytes => Some(vec![FfiType::ByteArray]),
                _ => None,
            },
            // Interface handles use `0` as the None value.
            Type::Interface { .. } | Type::CallbackInterface { .. } => Some(vec![FfiType::Int64]),
            _ => None,
        },
        _ => None,
    }
}

/// Maximum number of JVM parameter slots a method can have.
///
/// The JVM refuses to load a class that has a method over this limit.
/// For us, that's the `Scaffolding` object if a native method takes too many arguments, and the
/// class for the top-level functions if a lift function does.
/// All native methods are in `Scaffolding`, so one method over the limit breaks every call.
///
/// See <https://docs.oracle.com/javase/specs/jvms/se17/html/jvms-4.html#jvms-4.3.3>
pub const MAX_JVM_PARAMETER_SLOTS: usize = 255;

/// Maximum number of JVM parameter slots that a record or enum can be deconstructed into.
///
/// Types that would need more slots than this are passed as a FFI buffer instead.
///
/// This is slightly lower than [MAX_JVM_PARAMETER_SLOTS], since the generated functions add their
/// own parameters to the FFI values of a type:
///   * `this`, for the constructor of the deconstructed class
///   * a return pointer or oneshot handle, when Kotlin returns the value to Rust
///   * a flag, for each `Option` around the type
pub const MAX_DECONSTRUCTED_SLOTS: usize = MAX_JVM_PARAMETER_SLOTS - 8;

/// Knows the FFI types for each type
#[derive(Default, Clone)]
pub struct FfiTypeOracle {
    // Map user types to their FFI types
    user_type_map: HashMap<Type, Vec<FfiType>>,
    // Records and enums that are passed as a FFI buffer, rather than being deconstructed
    buffer_types: HashSet<Type>,
}

impl FfiTypeOracle {
    /// Is this type passed as a FFI buffer, rather than being deconstructed?
    pub fn is_passed_as_buffer(&self, ty: &Type) -> bool {
        self.buffer_types.contains(ty)
    }

    /// Add the FFI types for a record or enum
    ///
    /// This falls back to a FFI buffer if deconstructing the type would take too many slots.
    fn insert_deconstructable(&mut self, ty: &Type, ffi_types: Vec<FfiType>) {
        if jvm_parameter_slots(&ffi_types) > MAX_DECONSTRUCTED_SLOTS {
            self.buffer_types.insert(ty.clone());
            self.user_type_map
                .insert(ty.clone(), vec![FfiType::ByteBuffer]);
        } else {
            self.user_type_map.insert(ty.clone(), ffi_types);
        }
    }

    pub fn get_ffi_types(&self, ty: &Type) -> Result<Vec<FfiType>> {
        Ok(if let Some(ffi_types) = standard_ffi_type_mapping(ty) {
            ffi_types
        } else if let Some(ffi_types) = self.user_type_map.get(ty) {
            ffi_types.clone()
        } else {
            bail!("Can't find FFI types for {ty:?}")
        })
    }

    pub fn lowers_to_primitive(&self, ty: &Type) -> Result<bool> {
        self.get_ffi_types(ty).map(|ffi_types| ffi_types.len() == 1)
    }

    pub fn add_type_definitions(
        &mut self,
        sorted_type_definitions: &[general::TypeDefinition],
    ) -> Result<()> {
        for type_def in sorted_type_definitions {
            self.add_type_definition(type_def)
                .with_context(|| format!("while processing {:?}", type_def.self_type()))?;
        }
        Ok(())
    }

    pub fn add_type_definition(&mut self, type_def: &general::TypeDefinition) -> Result<()> {
        match type_def {
            general::TypeDefinition::Record(rec) => {
                let mut ffi_types = vec![];
                for f in rec.fields.iter() {
                    ffi_types.extend(self.get_ffi_types(&f.ty.ty)?)
                }
                self.insert_deconstructable(&rec.self_type.ty, ffi_types);
            }
            general::TypeDefinition::Enum(en) => {
                if matches!(en.shape, EnumShape::Error { flat: true }) {
                    // Flat enums always lower to a discriminant plus a string value
                    self.user_type_map.insert(
                        en.self_type.ty.clone(),
                        vec![FfiType::Int32, FfiType::String],
                    );
                    return Ok(());
                }
                // Start with just a i32 for the variant index, we'll add to this as we process each
                // variant
                let mut all_ffi_types = vec![FfiType::Int32];
                for v in en.variants.iter() {
                    let mut field_ffi_types = vec![];
                    for f in v.fields.iter() {
                        field_ffi_types.extend(self.get_ffi_types(&f.ty.ty)?);
                    }
                    // Extend `all_ffi_types` with the new FFI types for this variant.
                    // However, if there already is an existing ffi type, then we can re-use it.
                    let mut existing_types: HashSet<FfiType> =
                        all_ffi_types.iter().skip(1).cloned().collect();
                    for ffi_type in field_ffi_types {
                        if !existing_types.remove(&ffi_type) {
                            all_ffi_types.push(ffi_type);
                        }
                    }
                }
                self.insert_deconstructable(&en.self_type.ty, all_ffi_types);
            }
            general::TypeDefinition::Optional(opt) => {
                if standard_ffi_type_mapping(&opt.self_type.ty).is_none() {
                    let mut ffi_types = vec![FfiType::Boolean];
                    ffi_types.extend(self.get_ffi_types(&opt.inner.ty)?);
                    self.user_type_map
                        .insert(opt.self_type.ty.clone(), ffi_types);
                }
            }
            general::TypeDefinition::Custom(custom) => {
                let ffi_types = self.get_ffi_types(&custom.builtin.ty)?;
                self.user_type_map
                    .insert(custom.self_type.ty.clone(), ffi_types);
            }
            _ => (),
        }
        Ok(())
    }
}

/// Number of JVM parameter slots needed to pass a list of FFI types
pub fn jvm_parameter_slots<'a>(ffi_types: impl IntoIterator<Item = &'a FfiType>) -> usize {
    ffi_types
        .into_iter()
        .map(FfiType::jvm_parameter_slots)
        .sum()
}

impl FfiType {
    /// Number of JVM parameter slots this type takes (`long` and `double` take 2)
    pub fn jvm_parameter_slots(&self) -> usize {
        match self {
            Self::Int64 | Self::Float64 => 2,
            _ => 1,
        }
    }

    pub fn type_kt(&self) -> &'static str {
        match self {
            Self::Int8 => "Byte",
            Self::Int16 => "Short",
            Self::Int32 => "Int",
            Self::Int64 => "Long",
            Self::Float32 => "Float",
            Self::Float64 => "Double",
            Self::Boolean => "Boolean",
            // String/byte types are nullable so that we efficiently implement Option types by using
            // `null` as the `None` value.  Also, we can use `null` as a default/uninitialized
            // value.
            Self::String => "String?",
            Self::ByteArray => "kotlin.ByteArray?",
            Self::ShortArray => "kotlin.ShortArray?",
            Self::IntArray => "kotlin.IntArray?",
            Self::LongArray => "kotlin.LongArray?",
            Self::FloatArray => "kotlin.FloatArray?",
            Self::DoubleArray => "kotlin.DoubleArray?",
            Self::ByteBuffer => "java.nio.ByteBuffer?",
        }
    }

    pub fn type_rs(&self) -> &'static str {
        match self {
            Self::Int8 => "i8",
            Self::Int16 => "i16",
            Self::Int32 => "i32",
            Self::Int64 => "i64",
            Self::Float32 => "f32",
            Self::Float64 => "f64",
            Self::Boolean => "bool",
            // JNI uses the `jstring` type, we convert to `String` in the lift/lower functions.
            Self::String => "uniffi_jni::jstring",
            Self::ByteArray => "uniffi_jni::jbyteArray",
            Self::ShortArray => "uniffi_jni::jshortArray",
            Self::IntArray => "uniffi_jni::jintArray",
            Self::LongArray => "uniffi_jni::jlongArray",
            Self::FloatArray => "uniffi_jni::jfloatArray",
            Self::DoubleArray => "uniffi_jni::jdoubleArray",
            Self::ByteBuffer => "uniffi_jni::jobject",
        }
    }

    /// Default/uninitialized value
    pub fn default_kt(&self) -> &'static str {
        match self {
            Self::Int8 => "0.toByte()",
            Self::Int16 => "0.toShort()",
            Self::Int32 => "0",
            Self::Int64 => "0L",
            Self::Float32 => "0.0f",
            Self::Float64 => "0.0",
            Self::Boolean => "false",
            Self::String
            | Self::ByteArray
            | Self::ShortArray
            | Self::IntArray
            | Self::LongArray
            | Self::FloatArray
            | Self::DoubleArray
            | Self::ByteBuffer => "null",
        }
    }

    /// String for this type when used in a JNI signature
    pub fn jni_signature(&self) -> &'static str {
        match self {
            Self::Int8 => "B",
            Self::Int16 => "S",
            Self::Int32 => "I",
            Self::Int64 => "J",
            Self::Float32 => "F",
            Self::Float64 => "D",
            Self::Boolean => "Z",
            Self::String => "Ljava/lang/String;",
            Self::ByteBuffer => "Ljava/nio/ByteBuffer;",
            Self::ByteArray => "[B",
            Self::ShortArray => "[S",
            Self::IntArray => "[I",
            Self::LongArray => "[J",
            Self::FloatArray => "[F",
            Self::DoubleArray => "[D",
        }
    }

    /// Field name for the `jvalue` union type
    pub fn jvalue_field(&self) -> &'static str {
        match self {
            Self::Int8 => "b",
            Self::Int16 => "s",
            Self::Int32 => "i",
            Self::Int64 => "j",
            Self::Float32 => "f",
            Self::Float64 => "d",
            Self::Boolean => "z",
            Self::String
            | Self::ByteArray
            | Self::ShortArray
            | Self::IntArray
            | Self::LongArray
            | Self::FloatArray
            | Self::DoubleArray
            | Self::ByteBuffer => "l",
        }
    }
}

impl FfiArgument {
    pub fn name_kt(&self) -> String {
        format!("`{}`", self.name.to_lower_camel_case())
    }

    pub fn name_rs(&self) -> String {
        names::escape_rust(&self.name)
    }
}
