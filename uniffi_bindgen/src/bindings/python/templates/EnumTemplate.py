{#
# Python has a built-in `enum` module which is nice to use, but doesn't support
# variants with associated data. So, we switch here, and generate a stdlib `enum`
# when none of the variants have associated data, or a generic nested-class
# construct when they do.
#}
{%- let type_name = e.self_type.type_name %}
{%- let uniffi_trait_methods = e.uniffi_trait_methods %}

{% if e.is_flat %}

class {{ type_name }}(enum.Enum):
    {{ e.docstring|docstring(4) -}}
    {%- for variant in e.variants %}
    {{ variant.name }} = {{ variant.discr.py_lit }}
    {{ variant.docstring|docstring(4) -}}
    {% endfor %}

    {%- for meth in e.methods -%}
    {%- let callable = meth.callable %}
    {% if callable.is_async() %}async {% endif %}def {{ callable.name }}(self, {% include "CallableArgs.py" %}) -> {{ callable.return_type.type_name }}:
        {{ meth.docstring|docstring(8) -}}
        {%- filter indent(8) %}
        {%- include "CallableBody.py" %}
        {%- endfilter %}
    {%- endfor %}
{% else %}

class {{ type_name }}:
    {{ e.docstring|docstring(4) -}}
    def __init__(self):
        raise RuntimeError("{{ type_name }} cannot be instantiated directly")

    {#-
     # The enum type stores each variant as a class attribute, IOW as nested classes.
     # However, we can't set that value yet since we haven't defined the variant classes
     #}
    {%- for variant in e.variants %}
    {{ variant.name }}: _uniffi_builtins.type = None # type: ignore
    {%- endfor %}

    # For each variant, we have `is_NAME` and `is_name` methods for easily checking
    # whether an instance is that variant.
    {%- for variant in e.variants %}
    def is_{{ variant.name }}(self) -> _uniffi_builtins.bool:
        return _uniffi_builtins.isinstance(self, {{ type_name }}.{{ variant.name }})

    {#- We used to think we used `is_NAME` but did `is_name` instead. In #2270 we decided to do both. #}
    {%- if variant.name != variant.name.to_snake_case() %}
    def is_{{ variant.name.to_snake_case() }}(self) -> _uniffi_builtins.bool:
        return _uniffi_builtins.isinstance(self, {{ type_name }}.{{ variant.name }})
    {%- endif %}
    {%- endfor %}

    {%- for meth in e.methods -%}
    {%- let callable = meth.callable %}
    {% if callable.is_async() %}async {% endif %}def {{ callable.name }}(self, {% include "CallableArgs.py" %}) -> {{ callable.return_type.type_name }}:
        {{ meth.docstring|docstring(8) -}}
        {%- filter indent(8) %}
        {%- include "CallableBody.py" %}
        {%- endfilter %}
    {%- endfor %}

# Each enum variant is a nested class of the enum itself.
{% for variant in e.variants -%}
{% if e.frozen -%}
@dataclass(frozen=True, eq=False)
{% else -%}
@dataclass
{% endif -%}
class {{ variant.class_name_py }}({{ type_name }}):
    {{ variant.docstring|docstring(8) -}}

{%-  if variant.has_unnamed_fields() %}
    def __init__(self, *values):
        if _uniffi_builtins.len(values) != {{ variant.fields.len() }}:
            raise TypeError(f"Expected {{ variant.fields.len() }} arguments, found {_uniffi_builtins.len(values)}")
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

{% filter indent(4) %}
{% include "UniffiTraitImpls.py" %}
{% endfilter %}

{# "builtin" methods not handled by a uniffi_trait #}
{%-     if uniffi_trait_methods.display_fmt.is_none() %}
    def __str__(self):
        return f"{{ type_name }}.{{ variant.name }}{self._values!r}"
{%-     endif %}

{%-     if uniffi_trait_methods.eq_eq.is_none() %}
    def __eq__(self, other):
        if not _uniffi_builtins.isinstance(other, {{ type_name }}):
            return NotImplemented
        if not other.is_{{ variant.name }}():
            return False
        return self._values == other._values

{%-         if e.frozen && uniffi_trait_methods.hash_hash.is_none() %}

    def __hash__(self):
        return _uniffi_builtins.hash(("{{ variant.name }}", self._values))
{%-         endif %}
{%-     endif %}

{%-  else %}
    def __init__(self, {% for field in variant.fields %}
    {{- field.name }}: {{- field.type_annotation}}
    {%- if let Some(default) = field.default %} = {{ default.arg_literal }}{% endif %}
    {%- if !loop.last %}, {% endif %}
    {%- endfor %}):
    {%- for field in variant.fields %}
        {%- match field.default %}
        {%- when None %}
        {%- if e.frozen %}
        self.{{ field.name }}: {{ field.type_annotation }}
        _uniffi_builtins.object.__setattr__(self, "{{ field.name }}", {{ field.name }})
        {%- else %}
        self.{{ field.name }} = {{ field.name }}
        {%- endif %}
        {%- when Some(default) %}
        {%- if default.is_arg_literal() %}
        {%- if e.frozen %}
        self.{{ field.name }}: {{ field.type_annotation }}
        _uniffi_builtins.object.__setattr__(self, "{{ field.name }}", {{ field.name }})
        {%- else %}
        self.{{ field.name }} = {{ field.name }}
        {%- endif %}
        {%- else %}
        {%- if e.frozen %}
        self.{{ field.name }}: {{ field.type_annotation }}
        {%- endif %}
        if {{ field.name }} is {{ default.arg_literal }}:
            {%- if e.frozen %}
            _uniffi_builtins.object.__setattr__(self, "{{ field.name }}", {{ default.py_default }})
            {%- else %}
            self.{{ field.name }} = {{ default.py_default }}
            {%- endif %}
        else:
            {%- if e.frozen %}
            _uniffi_builtins.object.__setattr__(self, "{{ field.name }}", {{ field.name }})
            {%- else %}
            self.{{ field.name }} = {{ field.name }}
            {%- endif %}
        {%- endif %}
        {%- endmatch %}
        {# not sure what to do with docstrings - see #2552, suggests putting them after the field init #}
        {{ field.docstring|docstring(8) -}}
    {%- endfor %}
        pass

{% filter indent(4) %}
{%      include "UniffiTraitImpls.py" %}
{% endfilter %}
{# "builtin" methods not handled by a uniffi_trait #}
{%-     if uniffi_trait_methods.display_fmt.is_none() %}
    def __str__(self):
        return "{{ type_name }}.{{ variant.name }}({% for field in variant.fields %}{{ field.name }}={}{% if loop.last %}{% else %}, {% endif %}{% endfor %})".format({% for field in variant.fields %}self.{{ field.name }}{% if loop.last %}{% else %}, {% endif %}{% endfor %})
{%-     endif %}
{%-     if uniffi_trait_methods.eq_eq.is_none() %}
    def __eq__(self, other):
        if not _uniffi_builtins.isinstance(other, {{ type_name }}):
            return NotImplemented
        if not other.is_{{ variant.name }}():
            return False
        {%- for field in variant.fields %}
        if self.{{ field.name }} != other.{{ field.name }}:
            return False
        {%- endfor %}
        return True

{%-         if e.frozen && uniffi_trait_methods.hash_hash.is_none() %}

    def __hash__(self):
        return _uniffi_builtins.hash(("{{ variant.name }}", {% for field in variant.fields %}self.{{ field.name }}, {% endfor %}))
{%-         endif %}
{%-     endif %}
{%-  endif %}

{% endfor %}

# Now, make each nested variant class be a subclass of the main enum class.
{% for variant in e.variants -%}
{{ type_name }}.{{ variant.name }} = {{ variant.class_name_py }}
{% endfor %}

{% if e.frozen %}
{% for variant in e.variants %}
_uniffi_patch_frozen_dataclass({{ type_name }}.{{ variant.name }})
{% endfor %}
{% endif %}

{% endif %}

class {{ e.self_type.ffi_converter_name }}(_UniffiConverterRustBuffer):
    @staticmethod
    def read(buf):
        variant = buf.read_i32()

        {%- for variant in e.variants %}
        if variant == {{ loop.index }}:
            {%- if e.is_flat %}
            return {{ type_name }}.{{variant.name}}
            {%- else %}
            return {{ type_name }}.{{variant.name}}(
                {%- for field in variant.fields %}
                {{ field.ty.ffi_converter_name }}.read(buf),
                {%- endfor %}
            )
            {%- endif %}
        {%- endfor %}
        raise InternalError("Raw enum value doesn't match any cases")

    @staticmethod
    def check_lower(value):
        {%- if e.variants.is_empty() %}
        pass
        {%- else %}
        {%- for variant in e.variants %}
        {%- if e.is_flat %}
        if value == {{ type_name }}.{{ variant.name }}:
        {%- else %}
        if value.is_{{ variant.name }}():
        {%- endif %}
            {%- for field in variant.fields %}
            {%- if variant.has_unnamed_fields() %}
            {{ field.ty.ffi_converter_name }}.check_lower(value._values[{{ loop.index0 }}])
            {%- else %}
            {{ field.ty.ffi_converter_name }}.check_lower(value.{{ field.name }})
            {%- endif %}
            {%- endfor %}
            return
        {%- endfor %}
        raise ValueError(value)
        {%- endif %}

    @staticmethod
    def write(value, buf):
        {%- for variant in e.variants %}
        {%- if e.is_flat %}
        if value == {{ type_name }}.{{ variant.name }}:
            buf.write_i32({{ loop.index }})
        {%- else %}
        if value.is_{{ variant.name }}():
            buf.write_i32({{ loop.index }})
            {%- for field in variant.fields %}
            {%- if variant.has_unnamed_fields() %}
            {{ field.ty.ffi_converter_name }}.write(value._values[{{ loop.index0 }}], buf)
            {%- else %}
            {{ field.ty.ffi_converter_name }}.write(value.{{ field.name }}, buf)
            {%- endif %}
            {%- endfor %}
        {%- endif %}
        {%- endfor %}

