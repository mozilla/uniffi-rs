{%- if let Some(args_buffer) = callable.args_buffer %}
// There are too many arguments to pass them directly, so they're packed in a FFI buffer
val uniffiArgsBuffer = uniffi.Scaffolding.ffiBufferAlloc({{ args_buffer.size }}).order(java.nio.ByteOrder.nativeOrder())
{%- endif %}
{%- for arg in callable.arguments_including_receiver() %}
{%- if let Some(offset) = arg.buffer_offset() %}
{{ package.name }}.uniffi.{{ arg.ty.write_fn_kt() }}(uniffiArgsBuffer, {{ offset }}, {{ arg.name_kt() }})
{%- else %}
val uniffiArgLowered{{ arg.index }} = {{ package.name }}.uniffi.{{ arg.lower_fn_kt() }}({{ arg.name_kt() }})
{%- endif %}
{%- endfor %}

val uniffiReturn = {{ package.name }}.uniffi.Scaffolding.{{ jni_method_name }}(
    {%- for arg in callable.arguments_including_receiver() %}
    {%- if arg.buffer_offset().is_none() %}
    {%- for (var, _) in arg.ty.ffi_values_kt(format!("uniffiArgLowered{}", arg.index)) %}
    {{ var }},
    {%- endfor %}
    {%- endif %}
    {%- endfor %}
    {%- if callable.args_buffer.is_some() %}
    uniffiArgsBuffer,
    {%- endif %}
)
{%- if callable.is_async %}
val uniffiReturnAwaited = {{ package.name }}.uniffi.{{ callable.result.async_await_future_fn() }}(uniffiReturn)
{%- endif %}

{%- for arg in callable.arguments_including_receiver() %}
{%- if arg.is_passed_as_borrowed_object() %}
// Use a reachability fence to ensure this object isn't finalized while the handle is borrowed by
// the Rust side of things.
{{ arg.name_kt() }}.uniffiReachabilityFence()
{%- endif %}
{%- endfor %}

{%- if callable.is_async %}
return uniffiReturnAwaited
{%- else %}
{%- if callable.is_primary_constructor() %}
this.uniffiHandle = uniffiReturn
{%- else %}
{%- match callable.return_ffi() %}
{%- when ReturnFfi::Primitive { type_node, .. } %}
return {{ package.name }}.uniffi.{{ type_node.lift_fn_kt() }}(uniffiReturn)
{%- when ReturnFfi::Deconstruct { .. } %}
return uniffiReturn
{% when ReturnFfi::Void %}
{%- endmatch %}
{%- endif %}
{%- endif %}
