class {{ type_node.ffi_converter_name }}(_UniffiConverterRustBuffer):
    @staticmethod
    def read(buf):
        size = buf.read_i32()
        if size < 0:
            raise InternalError("Unexpected negative byte string length")
        return buf.read(size)

    @staticmethod
    def check_lower(value):
        try:
            _uniffi_builtins.memoryview(value)
        except TypeError:
            raise TypeError("a bytes-like object is required, not {!r}".format(_uniffi_builtins.type(value).__name__))

    @staticmethod
    def write(value, buf):
        value = _uniffi_builtins.bytes(value)
        buf.write_i32(_uniffi_builtins.len(value))
        buf.write(value)
