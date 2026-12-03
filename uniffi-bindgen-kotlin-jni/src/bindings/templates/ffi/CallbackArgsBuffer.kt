
// There are too many arguments to pass them directly, so they're packed in a FFI buffer
{%- for arg in meth.callable.arguments %}
{%- if arg.buffer_offset().is_some() %}
val {{ arg.name_kt() }}: {{ arg.ty.type_kt }}
{%- endif %}
{%- endfor %}
val uniffiArgs = {{ args_buffer.ffi_arg.name_kt() }}!!.order(java.nio.ByteOrder.nativeOrder())
try {
    {%- for arg in meth.callable.arguments %}
    {%- if let Some(offset) = arg.buffer_offset() %}
    {{ arg.name_kt() }} = {{ arg.ty.read_fn_kt() }}(uniffiArgs, {{ offset }})
    {%- endif %}
    {%- endfor %}
} finally {
    uniffi.Scaffolding.ffiBufferFree(uniffiArgs)
}
