{%- let type_name = e.self_type.type_name %}
# {{ type_name }}
# We want to define each variant as a nested class that's also a subclass,
# which is tricky in Python.  To accomplish this we're going to create each
# class separately, then manually add the child classes to the base class's
# __dict__.  All of this happens in dummy class to avoid polluting the module
# namespace.
class {{ type_name }}(Exception):
    {{ e.docstring|docstring(4) -}}
    pass

_UniffiTemp{{ type_name }} = {{ type_name }}

class {{ type_name }}:  # type: ignore
    {{ e.docstring|docstring(4) -}}
    {%- for variant in e.variants -%}
    {%- let variant_type_name = variant.name -%}
    {%- if e.is_flat %}
    class {{ variant_type_name }}(_UniffiTemp{{ type_name }}):
        {{ variant.docstring|docstring(8) -}}

        def __repr__(self):
            return "{{ type_name }}.{{ variant_type_name }}({})".format(_uniffi_builtins.repr(_uniffi_builtins.str(self)))
    {%- else %}
    {%- if e.frozen %}
    @dataclass(frozen=True, eq=False)
    {%- endif %}
    class {{ variant_type_name }}(_UniffiTemp{{ type_name }}):
        {{ variant.docstring|docstring(8) -}}

    {%-     if variant.has_unnamed_fields() %}
        def __init__(self, *values):
            if _uniffi_builtins.len(values) != {{ variant.fields.len() }}:
                raise TypeError(f"Expected {{ variant.fields.len() }} arguments, found {_uniffi_builtins.len(values)}")
            super().__init__(", ".join(_uniffi_builtins.map(_uniffi_builtins.repr, values)))
            {%- if e.frozen %}
            self._values: typing.Tuple[{% if variant.fields.is_empty() %}(){% else %}{% for field in variant.fields %}{{ field.type_annotation }}{% if !loop.last %}, {% endif %}{% endfor %}{% endif %}]
            _uniffi_builtins.object.__setattr__(self, "_values", values)
            {%- else %}
            self._values = values
            {%- endif %}

        def __getitem__(self, index):
            return self._values[index]

        # Name the values `_0`, `_1`, etc. so that `match` statements can use positional patterns.
        __match_args__ = ({% for field in variant.fields %}"_{{ loop.index0 }}"{% if !loop.last %}, {% else if loop.first %},{% endif %}{% endfor %})
    {%-     for field in variant.fields %}

        @_uniffi_builtins.property
        def _{{ loop.index0 }}(self) -> {{ field.type_annotation }}:
            return self._values[{{ loop.index0 }}]
    {%-     endfor %}

    {%-     else %}
        def __init__(self{% for field in variant.fields %}, {{ field.name }}{% endfor %}):
            {%- if !variant.fields.is_empty() %}
            super().__init__(", ".join([
                {%- for field in variant.fields %}
                "{{ field.name }}={!r}".format({{ field.name }}),
                {%- endfor %}
            ]))
            {%- for field in variant.fields %}
            {%- if e.frozen %}
            self.{{ field.name }}: {{ field.type_annotation }}
            _uniffi_builtins.object.__setattr__(self, "{{ field.name }}", {{ field.name }})
            {%- else %}
            self.{{ field.name }} = {{ field.name }}
            {%- endif %}
            {%- endfor %}
            {%- else %}
            pass
            {%- endif %}
    {%-     endif %}

        def __repr__(self):
            return "{{ type_name }}.{{ variant_type_name }}({})".format(_uniffi_builtins.str(self))

    {%-     for meth in e.methods -%}
    {%-     let callable = meth.callable %}
        {% if callable.is_async() %}async {% endif %}def {{ callable.name }}(self, {% include "CallableArgs.py" %}) -> {{ callable.return_type.type_name }}:
            {{ meth.docstring|docstring(12) -}}
    {%-         filter indent(12) %}
    {%-         include "CallableBody.py" %}
    {%-         endfilter %}
    {%-     endfor %}

    {%- endif %}
    _UniffiTemp{{ type_name }}.{{ variant_type_name }} = {{ variant_type_name }} # type: ignore
    {%- if e.frozen && !e.is_flat %}
    _uniffi_patch_frozen_dataclass({{ variant_type_name }})
    {%- endif %}
    {%- endfor %}

{{ type_name }} = _UniffiTemp{{ type_name }} # type: ignore
del _UniffiTemp{{ type_name }}


class {{ e.self_type.ffi_converter_name }}(_UniffiConverterRustBuffer):
    @staticmethod
    def read(buf):
        variant = buf.read_i32()
        {%- for variant in e.variants %}
        if variant == {{ loop.index }}:
            return {{ type_name }}.{{ variant.name }}(
                {%- if e.is_flat %}
                {{ builtin_types.string.ffi_converter_name }}.read(buf),
                {%- else %}
                {%- for field in variant.fields %}
                {{ field.ty.ffi_converter_name }}.read(buf),
                {%- endfor %}
                {%- endif %}
            )
        {%- endfor %}
        raise InternalError("Raw enum value doesn't match any cases")

    @staticmethod
    def check_lower(value):
        {%- if e.variants.is_empty() %}
        pass
        {%- else %}
        {%- for variant in e.variants %}
        if _uniffi_builtins.isinstance(value, {{ type_name }}.{{ variant.name }}):
            {%- for field in variant.fields %}
            {%-     if variant.has_unnamed_fields() %}
            {{ field.ty.ffi_converter_name }}.check_lower(value._values[{{ loop.index0 }}])
            {%-     else %}
            {{ field.ty.ffi_converter_name }}.check_lower(value.{{ field.name }})
            {%-     endif %}
            {%- endfor %}
            return
        {%- endfor %}
        {%- endif %}

    @staticmethod
    def write(value, buf):
        {%- for variant in e.variants %}
        if _uniffi_builtins.isinstance(value, {{ type_name }}.{{ variant.name }}):
            buf.write_i32({{ loop.index }})
            {%- for field in variant.fields %}
            {%-     if variant.has_unnamed_fields() %}
            {{ field.ty.ffi_converter_name }}.write(value._values[{{ loop.index0 }}], buf)
            {%-     else %}
            {{ field.ty.ffi_converter_name }}.write(value.{{ field.name }}, buf)
            {%-     endif %}
            {%- endfor %}
        {%- endfor %}
