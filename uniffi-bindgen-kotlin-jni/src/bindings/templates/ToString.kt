{%- if let Some(to_string) = uniffi_trait_methods.to_string() %}
{%- let callable = to_string.callable %}
{%- let jni_method_name = to_string.jni_method_name %}
// The local Rust `Display`/`Debug` implementation.
{{ override_kt }} fun toString(): String {
    {% filter indent(4) %}{% include "CallableBody.kt" %}{% endfilter %}
}
{%- endif %}
