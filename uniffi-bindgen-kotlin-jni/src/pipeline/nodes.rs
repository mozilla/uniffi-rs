/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use super::*;

uniffi_pipeline::use_prev_node!(general::EnumShape);
uniffi_pipeline::use_prev_node!(general::FieldsKind);
uniffi_pipeline::use_prev_node!(general::ObjectImpl);
uniffi_pipeline::use_prev_node!(general::PassBy);
uniffi_pipeline::use_prev_node!(general::Radix);
uniffi_pipeline::use_prev_node!(general::TraitKind);
uniffi_pipeline::use_prev_node!(general::Type);

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Root))]
#[map_node(root::map_root)]
pub struct Root {
    pub cdylib: Option<String>,
    pub packages: Vec<Package>,
    /// Type definitions that live in the `uniffi` package
    /// and are shared by other `uniffi` packages.
    pub shared_ffi_package_type_definitions: Vec<TypeDefinition>,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::BuiltinTypes))]
pub struct BuiltinTypes {
    pub u8: TypeNode,
    pub i8: TypeNode,
    pub u16: TypeNode,
    pub i16: TypeNode,
    pub u32: TypeNode,
    pub i32: TypeNode,
    pub u64: TypeNode,
    pub i64: TypeNode,
    pub f32: TypeNode,
    pub f64: TypeNode,
    pub string: TypeNode,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Namespace))]
#[map_node(packages::map_namespace)]
pub struct Package {
    pub name: String,
    pub crate_name: String,
    pub config: Config,
    pub functions: Vec<Function>,
    pub interfaces: Vec<Interface>,
    pub type_definitions: Vec<TypeDefinition>,
    pub imports: IndexSet<String>,
}

#[derive(Debug, Clone, MapNode, Node)]
#[map_node(from(general::TypeDefinition))]
#[allow(clippy::large_enum_variant)]
pub enum TypeDefinition {
    Record(Record),
    Enum(Enum),
    #[map_node(from(Interface))]
    Class(Class),
    CallbackInterface(CallbackInterface),
    Custom(CustomType),
    Box(BoxedType),
    Optional(OptionalType),
    Sequence(SequenceType),
    Map(MapType),
    Set(SetType),
    Simple(TypeNode),
    External(ExternalType),
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Record))]
#[map_node(records::map_record)]
pub struct Record {
    pub self_type: TypeNode,
    pub immutable: bool,
    pub name: String,
    pub orig_name: String,
    pub fields_kind: FieldsKind,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub uniffi_trait_methods: UniffiTraitMethods,
    pub docstring: Option<String>,
    pub recursive: bool,
    // Is this passed as a FFI buffer, rather than being deconstructed
    pub passed_as_buffer: bool,
    // Size of the record, when packed in a FFI buffer
    pub buffer_size: usize,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Enum))]
#[map_node(enums::map_enum)]
pub struct Enum {
    pub is_flat: bool,
    pub use_entries: bool,
    pub self_type: TypeNode,
    pub discr_type: TypeNode,
    pub discr_specified: bool,
    pub variants: Vec<Variant>,
    pub name: String,
    pub orig_name: String,
    pub base_classes: Vec<String>,
    pub methods: Vec<Method>,
    pub uniffi_trait_methods: UniffiTraitMethods,
    pub shape: EnumShape,
    pub kotlin_kind: KotlinEnumKind,
    pub non_exhaustive: bool,
    pub docstring: Option<String>,
    pub recursive: bool,
    pub ffi_fields: Vec<FfiField>,
    // Is this passed as a FFI buffer, rather than being deconstructed
    pub passed_as_buffer: bool,
    // Size of the enum, when packed in a FFI buffer
    pub buffer_size: usize,
}

/// Kotlin class for an exported interface
///
/// This is generated for objects and trait interfaces
#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Interface))]
#[map_node(interfaces::map_class)]
pub struct Class {
    pub name: String,
    pub orig_name: String,
    pub uniffi_trait_methods: UniffiTraitMethods,
    pub module_path: String,
    pub self_type: TypeNode,
    pub package_name: String,
    pub base_classes: Vec<String>,
    pub constructors: Vec<Constructor>,
    pub methods: Vec<Method>,
    pub docstring: Option<String>,
    pub crate_name: String,
    pub imp: ObjectImpl,
    /// Callback interface for trait interfaces
    pub callback_interface: Option<CallbackInterface>,
}

/// Kotlin Interface
///
/// This is generated for objects, trait interfaces and callback interfaces
#[derive(Debug, Clone, Node)]
pub struct Interface {
    pub name: String,
    pub methods: Vec<Method>,
    pub docstring: Option<String>,
}

/// Kotlin Callback interface
///
/// This implements a Rust trait by calling into Kotlin.
/// This is generated for trait interfaces and callback interfaces
#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::CallbackInterface))]
#[map_node(callbacks::map_callback_interface)]
pub struct CallbackInterface {
    pub self_type: TypeNode,
    pub name: String,
    pub orig_name: String,
    pub module_path: String,
    pub package_name: String,
    pub docstring: Option<String>,
    pub methods: Vec<CallbackMethod>,
    pub crate_name: String,
    pub for_trait_interface: bool,
}

/// Single method in a vtable
#[derive(Debug, Clone, Node, MapNode)]
pub struct CallbackMethod {
    pub callable: Callable,
    pub dispatch_fn_rs: String,
    pub dispatch_fn_kt: String,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::CustomType))]
#[map_node(custom::map_custom)]
pub struct CustomType {
    pub config: Option<CustomTypeConfig>,
    pub crate_name: String,
    pub self_type: TypeNode,
    pub name: String,
    pub builtin: TypeNode,
    pub docstring: Option<String>,
}

#[derive(Debug, Clone, Node)]
pub enum KotlinEnumKind {
    EnumClass { discr_type: Option<String> },
    FlatError,
    SealedClass,
}

#[derive(Debug, Clone, Node)]
pub struct Variant {
    pub name_kt: String,
    pub name: String,
    pub orig_name: String,
    pub discr: LiteralNode,
    pub fields_kind: FieldsKind,
    pub fields: Vec<Field>,
    pub docstring: Option<String>,
    pub used_ffi_fields: IndexSet<FfiField>,
}

#[derive(Debug, Clone, Node)]
pub struct Field {
    pub name: String,
    pub orig_name: String,
    pub index: usize,
    pub ty: TypeNode,
    pub default: Option<DefaultValueNode>,
    pub docstring: Option<String>,
    pub ffi_fields: Vec<FfiField>,
    // Offset of the field, when packed in a FFI buffer
    pub offset: usize,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Constructor))]
#[map_node(callables::map_constructor)]
pub struct Constructor {
    pub jni_method_name: String,
    pub callable: Callable,
    pub docstring: Option<String>,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Method))]
#[map_node(callables::map_method)]
pub struct Method {
    pub jni_method_name: String,
    pub callable: Callable,
    pub docstring: Option<String>,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Function))]
#[map_node(callables::map_function)]
pub struct Function {
    pub jni_method_name: String,
    pub docstring: Option<String>,
    pub callable: Callable,
}

#[derive(Debug, Clone, Node)]
pub struct Callable {
    pub id: u64,
    pub kind: CallableKind,
    pub name: String,
    pub orig_name: String,
    pub is_async: bool,
    /// `true` when async-ness came from a hand-written boxed-future return type rather than
    /// the `async` keyword / `#[async_trait]`. Used by the callback-interface scaffolding to
    /// emit a matching (late-bound) `fn … -> Pin<Box<dyn Future<…>>>` impl instead of an
    /// `#[async_trait] async fn`.
    pub desugared_async: bool,
    pub fully_qualified_name_rs: String,
    pub receiver: Option<Argument>,
    pub arguments: Vec<Argument>,
    /// Set if there are too many arguments to pass them all directly
    pub args_buffer: Option<ArgsBuffer>,
    pub result: CallableResult,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::CallableKind))]
pub enum CallableKind {
    Function,
    Method {
        self_type: TypeNode,
        takes_self_by_arc: bool,
    },
    Constructor {
        self_type: TypeNode,
        primary: bool,
    },
    VTableMethod {
        self_type: TypeNode,
        takes_self_by_arc: bool,
        for_callback_interface: bool,
    },
}

#[derive(Debug, Clone, Node)]
pub struct CallableResult {
    pub return_type: Option<TypeNode>,
    pub throws_type: Option<TypeNode>,
    pub return_ffi: ReturnFfi,
}

/// JNI method kind
///
/// This is returned by the `Package::jni_methods` function
pub enum JniMethodKind {
    // Normal function
    Function,
    // Normal method
    Method,
    // Trait method (most of these require special-cased logic)
    TraitMethodDebugFmt,
    TraitMethodDisplayFmt,
    TraitMethodEqEq,
    TraitMethodEqNe,
    TraitMethodHashHash,
    TraitMethodOrdCmp,
}

#[derive(Debug, Clone, Node)]
pub struct Argument {
    pub name: String,
    pub orig_name: String,
    pub index: usize,
    pub ty: TypeNode,
    pub pass_by: PassBy,
    pub optional: bool,
    pub ffi: ArgumentFfi,
    pub default: Option<DefaultValueNode>,
}

/// How an argument is passed across the FFI
#[derive(Debug, Clone, Node)]
pub enum ArgumentFfi {
    /// Use the standard lift and lower functions for the argument type
    Standard { ffi_args: Vec<FfiArgument> },
    /// Use custom/optimized lift and lower functions
    Custom {
        ffi_args: Vec<FfiArgument>,
        type_kt: String,
        lift_fn_rs: String,
        lower_fn_rs: String,
        lift_fn_kt: String,
        lower_fn_kt: String,
    },
    /// Pack the argument in the FFI buffer for the callable arguments, see [ArgsBuffer]
    Buffer { offset: usize },
}

/// FFI buffer for the arguments of a callable that don't fit in the JVM parameter slots
///
/// The arguments are packed like the fields of a record.
#[derive(Debug, Clone, Node)]
pub struct ArgsBuffer {
    pub ffi_arg: FfiArgument,
    pub size: usize,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::BoxedType))]
pub struct BoxedType {
    pub inner: TypeNode,
    pub self_type: TypeNode,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::OptionalType))]
#[map_node(compounds::map_optional)]
pub struct OptionalType {
    pub inner: TypeNode,
    pub self_type: TypeNode,
    // Offset of the `Some` value, when packed in a FFI buffer
    pub some_offset: usize,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::SequenceType))]
#[map_node(compounds::map_sequence)]
pub struct SequenceType {
    pub inner: TypeNode,
    pub self_type: TypeNode,
    // Size of each item, when packed in a FFI buffer
    pub item_size: usize,
    // Is this lifted/lowered as a primitive array
    pub is_primitive_array: bool,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::MapType))]
#[map_node(compounds::map_map)]
pub struct MapType {
    pub key: TypeNode,
    pub value: TypeNode,
    pub self_type: TypeNode,
    // Offset of the value data, when packed in a FFI buffer.
    // This is relative to the start of the current_item.
    pub value_offset: usize,
    // Size of each item, when packed in a FFI buffer
    pub item_size: usize,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::SetType))]
#[map_node(compounds::map_set)]
pub struct SetType {
    pub inner: TypeNode,
    pub self_type: TypeNode,
    // Size of each item, when packed in a FFI buffer
    pub item_size: usize,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::ExternalType))]
#[map_node(types::map_external_type)]
pub struct ExternalType {
    pub package_name: String,
    pub self_type: TypeNode,
}

/// Wrap `Type` so that we can add extra fields that are set for all variants.
#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::TypeNode))]
#[map_node(types::map_type_node)]
pub struct TypeNode {
    pub id: u64,
    pub has_from_unexpected_callback_error_impl: bool,
    pub ty: Type,
    pub type_rs: String,
    pub type_kt: String,
    /// JNI signature for this type.
    /// This is used to determine the JNI signature for the lift function return.
    /// All other cases use [FfiType::jni_signature()]
    pub jni_signature: String,
    pub is_used_as_error: bool,
    pub rust_calls_lift_kt: bool,
    pub ffi_types: Vec<FfiType>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Node)]
pub struct FfiField {
    pub index: usize,
    pub ty: FfiType,
}

/// Argument on the JNI FFI function
#[derive(Debug, Clone, Node, MapNode)]
pub struct FfiArgument {
    pub name: String,
    pub ty: FfiType,
}

#[derive(Debug, Clone, Node)]
pub enum ReturnFfi {
    /// JNI function returns a single primitive value
    Primitive {
        type_node: TypeNode,
        ffi_type: FfiType,
    },
    /// High-level type is deconstructed then returned
    ///
    /// The exact mechanics of this varies by call type, see DESIGN.md for details.
    Deconstruct {
        type_node: TypeNode,
        ffi_types: Vec<FfiType>,
    },
    Void,
}

/// Primitive type that's passed across the FFI using JNI
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Node)]
pub enum FfiType {
    Int8,
    Int16,
    Int32,
    Int64,
    Float32,
    Float64,
    Boolean,
    String,
    ByteArray,
    ShortArray,
    IntArray,
    LongArray,
    FloatArray,
    DoubleArray,
    ByteBuffer,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Literal))]
#[map_node(defaults::map_literal)]
pub struct LiteralNode {
    pub lit_kt: String,
    pub lit: Literal,
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::DefaultValue))]
#[map_node(defaults::map_default)]
pub struct DefaultValueNode {
    pub default_kt: String,
    pub default: DefaultValue,
}

/// Default value for a field/argument
///
/// This sets the arg/field type in the case where the user just specified `default`.
#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::DefaultValue))]
pub enum DefaultValue {
    Literal(Literal),
    Default(TypeNode),
}

#[derive(Debug, Clone, Node, MapNode)]
#[map_node(from(general::Literal))]
pub enum Literal {
    Boolean(bool),
    String(String),
    UInt(u64, Radix, TypeNode),
    Int(i64, Radix, TypeNode),
    Float(String, TypeNode),
    Enum(String, TypeNode),
    EmptySequence,
    EmptyMap,
    EmptySet,
    None,
    Some { inner: Box<DefaultValue> },
}

#[derive(Default, Debug, Clone, Node, MapNode)]
#[map_node(from(general::UniffiTraitMethods))]
pub struct UniffiTraitMethods {
    pub debug_fmt: Option<Method>,
    pub display_fmt: Option<Method>,
    pub eq_eq: Option<Method>,
    pub eq_ne: Option<Method>,
    pub hash_hash: Option<Method>,
    pub ord_cmp: Option<Method>,
}
