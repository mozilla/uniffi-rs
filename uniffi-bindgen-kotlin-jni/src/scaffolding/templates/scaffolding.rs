// Skip clippy checks for the generate bindings
#[allow(clippy::unused_unit)]
#[allow(clippy::let_unit_value)]
#[allow(clippy::type_complexity)]
#[allow(clippy::identity_op)]
#[allow(clippy::needless_question_mark)]
#[allow(clippy::unit_arg)]
#[allow(clippy::too_many_arguments)]
#[allow(unused)]
mod uniffi_bindgen_kotlin_jni_scaffolding {
    use ::uniffi_bindgen_kotlin_jni_runtime as uniffi_jni;
    use ::uniffi_bindgen_kotlin_jni_runtime::uniffi;
    use ::uniffi_bindgen_kotlin_jni_runtime::JniResultExt;

    {%- filter indent(4) %}{% include "async_shared.rs" %}{% endfilter %}
    {%- filter indent(4) %}{% include "callback_interface_shared.rs" %}{% endfilter %}
    {%- filter indent(4) %}{% include "ffi_buffer.rs" %}{% endfilter %}
    {%- filter indent(4) %}{% include "jni_support.rs" %}{% endfilter %}


    static UNIFFI_SCAFFOLDING: uniffi_jni::ScaffoldingClass = uniffi_jni::ScaffoldingClass::new();

    {%- for (package, type_node) in root.lift_kt_from_rust_types_shared() %}
    {%- let lift_var = package.lift_kt_from_rust_var(type_node) %}
    {%- let scaffolding = "UNIFFI_SCAFFOLDING" %}
    {% filter indent(4) %}{% include "lift_lower.rs" %}{% endfilter %}
    {%- endfor %}

    {%- for package in root.packages %}
    static UNIFFI_SCAFFOLDING_{{ package.crate_name|upper }}: uniffi_jni::ScaffoldingClass = uniffi_jni::ScaffoldingClass::new();

    #[unsafe(no_mangle)]
    unsafe extern "system" fn Java_{{ package.jni_symbol_name() }}_uniffi_UniffiKt_initialize(
        env: *mut uniffi_jni::JNIEnv,
        class: uniffi_jni::jclass,
    ) {
        unsafe {
            uniffi_jni::rust_call_with_env(env, |env| UNIFFI_SCAFFOLDING_{{ package.crate_name|upper }}.initialize(env, class));
        }
    }

    {%- for (jni_method_name, jni_method_kind, callable) in package.jni_methods() %}
    {%- filter indent(4) %}{% include "jni_method.rs" %}{% endfilter %}
    {%- endfor %}
    {%- include "async.rs" %}
    {%- include "type_definitions.rs" %}
    {%- for type_node in package.lift_kt_from_rust_types_local() %}
    {%- let lift_var = package.lift_kt_from_rust_var(type_node) %}
    {%- let scaffolding = "UNIFFI_SCAFFOLDING_{}"|format(package.crate_name|upper) %}
    {% filter indent(4) %}{% include "lift_lower.rs" %}{% endfilter %}
    {%- endfor %}
    {%- endfor %}

    {%- for type_def in root.unique_type_definitions() %}
    {%- match type_def %}
    {%- when TypeDefinition::Record(rec) %}
    {%- filter indent(4) %}{% include "record.rs" %}{% endfilter %}
    {%- when TypeDefinition::Enum(en) %}
    {%- filter indent(4) %}{% include "enum.rs" %}{% endfilter %}
    {%- when TypeDefinition::Class(cls) %}
    {%- filter indent(4) %}{% include "class.rs" %}{% endfilter %}
    {%- if let Some(cbi) = cls.callback_interface %}
    {%- filter indent(4) %}{% include "callback_interface.rs" %}{% endfilter %}
    {%- endif %}
    {%- when TypeDefinition::CallbackInterface(cbi) %}
    {%- filter indent(4) %}{% include "callback_interface.rs" %}{% endfilter %}
    {%- when TypeDefinition::Custom(custom) %}
    {%- filter indent(4) %}{% include "custom.rs" %}{% endfilter %}
    {%- when TypeDefinition::Box(box_) %}
    {%- filter indent(4) %}{% include "box.rs" %}{% endfilter %}
    {%- when TypeDefinition::Optional(opt) %}
    {%- filter indent(4) %}{% include "optional.rs" %}{% endfilter %}
    {%- when TypeDefinition::Sequence(seq) %}
    {%- filter indent(4) %}{% include "sequence.rs" %}{% endfilter %}
    {%- when TypeDefinition::Map(map) %}
    {%- filter indent(4) %}{% include "map.rs" %}{% endfilter %}
    {%- when TypeDefinition::Set(set) %}
    {%- filter indent(4) %}{% include "set.rs" %}{% endfilter %}
    {%- when TypeDefinition::Simple(type_node) %}
    {%- match type_node.ty %}
    {%- when Type::Timestamp %}
    {%- filter indent(4) %}{% include "timestamp.rs" %}{% endfilter %}
    {%- when Type::Duration %}
    {%- filter indent(4) %}{% include "duration.rs" %}{% endfilter %}
    {%- else %}
    {%- endmatch %}
    {%- when TypeDefinition::External(type_node) %}
    {# No scaffolding code needed #}
    {%- endmatch %}
    {%- endfor %}
}
