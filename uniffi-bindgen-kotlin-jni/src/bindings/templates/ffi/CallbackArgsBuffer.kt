
// There are too many arguments to pass them directly, so some are packed in a FFI buffer.
// Read those first, this way the buffer is always freed.
{%- for arg in meth.callable.arguments %}
{%- if arg.uses_buffer() %}
val {{ arg.name_kt() }}: {{ arg.ty.type_kt }}
{%- endif %}
{%- endfor %}
val uniffiArgsBuffer = {{ args_buffer.ffi_arg.name_kt() }}!!.order(java.nio.ByteOrder.nativeOrder())
try {
    {%- for arg in meth.callable.arguments %}
    {%- if let ArgumentFfi::Buffer { offset } = arg.ffi %}
    {{ arg.name_kt() }} = {{ arg.ty.read_fn_kt() }}(uniffiArgsBuffer, {{ offset }})
    {%- endif %}
    {%- endfor %}
} finally {
    uniffi.Scaffolding.ffiBufferFree(uniffiArgsBuffer)
}
