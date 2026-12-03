{%- let type_name = cbi.self_type.type_rs %}
{%- let trait_name = "{}::{}"|format(cbi.module_path, cbi.name_rs()) %}

#[derive(Debug)]
struct {{ cbi.impl_struct_rs() }} {
    handle: i64,
}

{%- if cbi.has_declared_async_method() %}#[uniffi::deps::async_trait::async_trait]{% endif %}
impl {{ trait_name }} for {{ cbi.impl_struct_rs() }} {
    {%- for meth in cbi.methods %}
    {%- let receiver = meth.callable.receiver.as_ref().expect("Callback interface receiver not set") %}
    {#- A method that is async because it returns a hand-written boxed future (rather than
        `async` / `#[async_trait]`) must be implemented as a plain `fn` returning
        `Pin<Box<dyn Future<…>>>` so its (late-bound) signature matches the trait. Methods
        declared with `async` are implemented via `#[async_trait]` as `async fn`. #}
    {%- if meth.callable.desugared_async %}
    fn {{ meth.callable.name_rs() }}(
        {%- if receiver.pass_by.is_borrowed() %}
        &self,
        {%- else %}
        self: ::std::sync::Arc<Self>,
        {%- endif %}
        {%- for a in meth.callable.arguments %}
        {{ a.name_rs() }}: {{ a.ty.type_rs }},
        {%- endfor %}
    ) -> ::std::pin::Pin<::std::boxed::Box<dyn ::std::future::Future<Output = {{ meth.callable.result.return_type_rs() }}> + ::std::marker::Send + {% if receiver.pass_by.is_borrowed() %}'_{% else %}'static{% endif %}>> {
        ::std::boxed::Box::pin(async move {
    {%- else %}
    {% if meth.callable.is_async %}async {% endif %}fn {{ meth.callable.name_rs() }}(
        {%- if receiver.pass_by.is_borrowed() %}
        &self,
        {%- else %}
        self: ::std::sync::Arc<Self>,
        {%- endif %}
        {%- for a in meth.callable.arguments %}
        {{ a.name_rs() }}: {{ a.ty.type_rs }},
        {%- endfor %}
    ) -> {{ meth.callable.result.return_type_rs() }} {
    {%- endif %}
        unsafe {
            let uniffi_result = {{ meth.dispatch_fn_rs }}(
                self.handle,
                {%- for a in meth.callable.arguments %}
                {{ a.name_rs() }},
                {%- endfor %}
            ){% if meth.callable.is_async %}.await{% endif %};
            match uniffi_result {
                Ok(v) => v,
                Err(e) => {
                    {%- if let Some(throws_type) = meth.callable.throws_type() %}
                    {%- if throws_type.has_from_unexpected_callback_error_impl %}
                    Err(<{{ throws_type.type_rs }} as ::std::convert::From<uniffi::UnexpectedUniFFICallbackError>>::from(
                        uniffi::UnexpectedUniFFICallbackError {
                            reason: e.to_string(),
                        }
                    ))
                    {%- else %}
                    panic!("Error calling UniFFI callback method: {e}")
                    {%- endif %}
                    {%- else %}
                    panic!("Error calling UniFFI callback method: {e}")
                    {%- endif %}
                }
            }
        }
    {%- if meth.callable.desugared_async %}
        })
    {%- endif %}
    }
    {%- endfor %}
}


{%- for meth in cbi.methods %}
{%- if !meth.callable.is_async %}
{# sync callback method #}
unsafe fn {{ meth.dispatch_fn_rs }}(
    uniffi_handle: ::std::primitive::i64,
    {%- for a in meth.callable.arguments %}
    {{ a.name_rs() }}: {{ a.ty.type_rs }},
    {%- endfor %}
) -> uniffi::Result<{{ meth.callable.result.return_type_rs() }}> {
    static METHOD: uniffi_jni::CachedStaticMethod = uniffi_jni::CachedStaticMethod::new(
        c"{{ cbi.package_jni_path() }}/uniffi/UniffiKt",
        c"{{ meth.dispatch_fn_kt }}",
        c"{{ meth.jni_signature() }}",
    );

    uniffi_jni::attach_current_thread(uniffi_get_global_jvm(), |uniffi_env| {
        {%- if meth.has_return_pointer() %}
        let mut return_value: ::std::option::Option<{{ meth.callable.result.return_type_rs() }}> = ::std::option::Option::None;
        {%- endif %}

        {%- if let Some(args_buffer) = meth.callable.args_buffer %}
        // There are too many arguments to pass them directly, so they're packed in a FFI buffer
        let uniffi_args_capacity = {{ args_buffer.size }};
        let uniffi_args_ptr = uniffi::ffibuffer::alloc(uniffi_args_capacity)?;
        {%- endif %}
        {%- for arg in meth.callable.arguments %}
        {%- if let Some(offset) = arg.buffer_offset() %}
        {{ arg.ty.write_fn_rs() }}(uniffi_args_ptr.add({{ offset }}), {{ arg.name_rs() }})?;
        {%- else %}
        let uniffi_arg_lowered{{ arg.index }} = {{ arg.ty.lower_fn_rs() }}(uniffi_env, {{ arg.name_rs() }})?;
        {%- endif %}
        {%- endfor %}
        {%- if meth.callable.args_buffer.is_some() %}
        let uniffi_args_buffer = uniffi_jni::lower_buffer(uniffi_env, uniffi_args_ptr, uniffi_args_capacity)?;
        {%- endif %}

        let uniffi_result = METHOD.{{ meth.jni_method_call_name() }}(uniffi_env, [
            uniffi_jni::jvalue {
                j: uniffi_handle,
            },
            {%- if meth.has_return_pointer() %}
            uniffi_jni::jvalue {
                j: (&raw mut return_value).expose_provenance() as ::std::primitive::i64,
            },
            {%- endif %}
            {%- for arg in meth.callable.arguments %}
            {%- if arg.buffer_offset().is_none() %}
            {%- for (var, ffi_type) in arg.ty.ffi_values_rs(format!("uniffi_arg_lowered{}", arg.index)) %}
            uniffi_jni::jvalue {
                {{ ffi_type.jvalue_field() }}: {{ var }},
            },
            {%- endfor %}
            {%- endif %}
            {%- endfor %}
            {%- if meth.callable.args_buffer.is_some() %}
            uniffi_jni::jvalue {
                l: uniffi_args_buffer,
            },
            {%- endif %}
        ]);

        match uniffi_result {
            Ok(uniffi_return) => {
                {%- if meth.has_return_pointer() %}
                let uniffi_return = match return_value {
                    Some(v) => return Ok(v),
                    {%- match meth.callable.return_ffi() %}
                    {%- when ReturnFfi::Deconstruct { .. } %}
                    None => uniffi::deps::anyhow::bail!(
                        "UniFFI internal error in {{ meth.callable.name_rs() }}: no return value set"
                    ),
                    {%- when ReturnFfi::Primitive { type_node, .. } %}
                    None => {{ type_node.lift_fn_rs() }}(uniffi_env, uniffi_return)?,
                    {%- when ReturnFfi::Void %}
                    None => ()
                    {%- endmatch %}
                };
                {%- else %}
                {%- match meth.callable.return_ffi() %}
                {%- when ReturnFfi::Primitive { type_node, .. } %}
                let uniffi_return = {{ type_node.lift_fn_rs() }}(uniffi_env, uniffi_return)?;
                {%- when ReturnFfi::Void %}
                let uniffi_return = ();
                {%- when ReturnFfi::Deconstruct { .. } %}
                {# not possible, there's always a return pointer for ReturnFfi::Deconstruct #}
                {%- endmatch %}
                {%- endif %}

                {%- if meth.callable.throws_type().is_none() %}
                Ok(uniffi_return)
                {%- else %}
                Ok(Ok(uniffi_return))
                {%- endif %}
            }
            Err(uniffi_exc) => {
                // Callback threw, handle the exception as best we can
                ((**uniffi_env).v1_2.ExceptionClear)(uniffi_env);
                Err(uniffi::deps::anyhow::anyhow!("{}", uniffi_jni::throwable_get_message(uniffi_env, uniffi_exc)))
            }
        }
    })
}
{% else %}
{# async callback method #}
async unsafe fn {{ meth.dispatch_fn_rs }}(
    uniffi_handle: ::std::primitive::i64,
    {%- for a in meth.callable.arguments %}
    {{ a.name_rs() }}: {{ a.ty.type_rs }},
    {%- endfor %}
) -> uniffi::Result<{{ meth.callable.result.return_type_rs() }}> {
    static METHOD: uniffi_jni::CachedStaticMethod = uniffi_jni::CachedStaticMethod::new(
        c"{{ cbi.package_jni_path() }}/uniffi/UniffiKt",
        c"{{ meth.dispatch_fn_kt }}",
        c"{{ meth.jni_signature() }}",
    );

    let (uniffi_sender, uniffi_receiver) = uniffi::oneshot::channel::<uniffi::Result<{{ meth.callable.result.return_type_rs() }}>>();
    uniffi_jni::attach_current_thread(uniffi_get_global_jvm(), |uniffi_env| -> uniffi::Result<()> {
        {%- if let Some(args_buffer) = meth.callable.args_buffer %}
        // There are too many arguments to pass them directly, so they're packed in a FFI buffer
        let uniffi_args_capacity = {{ args_buffer.size }};
        let uniffi_args_ptr = uniffi::ffibuffer::alloc(uniffi_args_capacity)?;
        {%- endif %}
        {%- for arg in meth.callable.arguments %}
        {%- if let Some(offset) = arg.buffer_offset() %}
        {{ arg.ty.write_fn_rs() }}(uniffi_args_ptr.add({{ offset }}), {{ arg.name_rs() }})?;
        {%- else %}
        let uniffi_arg_lowered_{{ arg.index }} = {{ arg.ty.lower_fn_rs() }}(uniffi_env, {{ arg.name_rs() }})?;
        {%- endif %}
        {%- endfor %}
        {%- if meth.callable.args_buffer.is_some() %}
        let uniffi_args_buffer = uniffi_jni::lower_buffer(uniffi_env, uniffi_args_ptr, uniffi_args_capacity)?;
        {%- endif %}

        METHOD.{{ meth.jni_method_call_name() }}(uniffi_env, [
            uniffi_jni::jvalue {
                j: uniffi_handle,
            },
            uniffi_jni::jvalue {
                j: uniffi_sender.into_raw().expose_provenance() as ::std::primitive::i64,
            },
            {%- for arg in meth.callable.arguments %}
            {%- if arg.buffer_offset().is_none() %}
            {%- for (var, ffi_type) in arg.ty.ffi_values_rs(format!("uniffi_arg_lowered_{}", arg.index)) %}
            uniffi_jni::jvalue {
                {{ ffi_type.jvalue_field() }}: {{ var }},
            },
            {%- endfor %}
            {%- endif %}
            {%- endfor %}
            {%- if meth.callable.args_buffer.is_some() %}
            uniffi_jni::jvalue {
                l: uniffi_args_buffer,
            },
            {%- endif %}
        ]).to_anyhow_result(uniffi_env, "{{ meth.jni_method_call_name() }}")?;
        uniffi::Result::Ok(())
    })?;
    uniffi_receiver.await
}
{% endif %}
{% endfor %}

impl Drop for {{ cbi.impl_struct_rs() }} {
    fn drop(&mut self) {
        static METHOD: uniffi_jni::CachedStaticMethod = uniffi_jni::CachedStaticMethod::new(
            c"{{ cbi.package_jni_path() }}/uniffi/UniffiKt",
            c"{{ cbi.free_fn_kt() }}",
            c"(J)V",
        );

        // Safety:
        //
        // * uniffi_get_global_jvm() returns a valid JavaVM pointer
        // * The arguments match the method signature
        unsafe {
            uniffi_jni::attach_current_thread(uniffi_get_global_jvm(), |env| {
                if METHOD.call_void(env, [
                    uniffi_jni::jvalue {
                        j: self.handle,
                    }
                ]).is_err() {
                    ((**env).v1_2.ExceptionClear)(env);
                    eprintln!("Exception calling {{ cbi.free_fn_kt() }}");
                }
            });
        }
    }
}

{% if !cbi.for_trait_interface %}
unsafe fn {{ cbi.self_type.lift_fn_rs() }}(
    uniffi_env: *mut uniffi_jni::JNIEnv,
    v0: ::std::primitive::i64,
) -> uniffi::Result<{{ type_name }}> {
    Ok(::std::boxed::Box::new({{ cbi.impl_struct_rs() }} {
        handle: v0
    }))
}

unsafe fn {{ cbi.self_type.read_fn_rs() }}(
    ptr: *mut ::std::primitive::u8,
) -> uniffi::Result<{{ type_name }}> {
    let handle = uniffi::ffibuffer::read_i64(ptr)?;
    Ok(::std::boxed::Box::new({{ cbi.impl_struct_rs() }} {
        handle
    }))
}

// Note: no write or lower function, since passing callback interfaces from Rust to Kotlin is not allowed

{%- endif %}
