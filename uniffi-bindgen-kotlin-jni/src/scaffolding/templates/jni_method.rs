{%- if !callable.is_async %}
#[unsafe(no_mangle)]
unsafe extern "system" fn Java_{{ package.jni_symbol_name() }}_uniffi_Scaffolding_{{ jni_method_name }}(
    uniffi_env: *mut uniffi_jni::JNIEnv,
    _: *mut uniffi_jni::jclass,
    {%- for ffi_arg in callable.ffi_arguments_including_receiver() %}
    {{ ffi_arg.name_rs() }}: {{ ffi_arg.ty.type_rs() }},
    {%- endfor %}
)
{%- match callable.return_ffi() %}
{%- when ReturnFfi::Primitive { ffi_type, .. } %} -> {{ ffi_type.type_rs() }}
{%- when ReturnFfi::Deconstruct { .. } %} -> uniffi_jni::jobject
{%- when ReturnFfi::Void %}
{%- endmatch %}
{
    uniffi::trace!("Calling {{ callable.name }}");
    unsafe {
        uniffi_jni::rust_call_with_env(uniffi_env, |uniffi_env| {
            {%- if let Some(args_buffer) = callable.args_buffer %}
            // There are too many arguments to pass them directly, so some are packed in a FFI buffer.
            // Read those before handling any errors, this way the buffer is always freed.
            let (uniffi_args_ptr, uniffi_args_capacity) = uniffi_jni::lift_buffer(uniffi_env, {{ args_buffer.ffi_arg.name_rs() }})?;
            {%- for arg in callable.arguments_including_receiver() %}
            {%- if let ArgumentFfi::Buffer { offset } = arg.ffi %}
            let uniffi_lift_result_{{ loop.index0 }} = {{ arg.ty.read_fn_rs() }}(uniffi_args_ptr.add({{ offset }}));
            {%- endif %}
            {%- endfor %}
            uniffi::ffibuffer::free(uniffi_args_ptr, uniffi_args_capacity);
            {%- endif %}
            {%- for arg in callable.arguments_including_receiver() %}
            {%- if !arg.uses_buffer() %}
            let uniffi_lift_result_{{ loop.index0 }} = {{ arg.lift_fn_rs() }}(
                uniffi_env,
                {%- for ffi_arg in arg.ffi_args() %}
                {{ ffi_arg.name_rs() }},
                {%- endfor %}
            );
            {%- endif %}
            let uniffi_arg_lifted_{{ loop.index0 }} = match uniffi_lift_result_{{ loop.index0 }} {
                Ok(v) => v,
                Err(uniffi_err) => {
                    {%- if let Some(throws_type) = callable.throws_type() %}
                    // If we can, downcast the anyhow error the callable error type and throw that.
                    let uniffi_err = uniffi_err.downcast::<{{ throws_type.type_rs }}>()?;
                    let uniffi_err_deconstructed = {{ throws_type.lower_fn_rs() }}(uniffi_env, uniffi_err)?;
                    let uniffi_err_obj = {{ package.lift_kt_from_rust_var(throws_type) }}.call_object(
                        uniffi_env,
                        [
                            {%- for (var, ffi_type) in throws_type.ffi_values_rs("uniffi_err_deconstructed") %}
                            uniffi_jni::jvalue {
                                {{ ffi_type.jvalue_field() }}: {{ var }},
                            },
                            {%- endfor %}
                        ]
                    ).to_anyhow_result(uniffi_env, "{{ throws_type.lift_fn_kt() }}")?;
                    if ((**uniffi_env).v1_4.Throw)(uniffi_env, uniffi_err_obj) != 0 {
                        uniffi::deps::anyhow::bail!("Failed to throw exception for {{ jni_method_name }}");
                    }
                    return uniffi::Result::Ok(::std::default::Default::default());
                    {%- else %}
                    return Err(uniffi_err);
                    {%- endif %}
                }
            };
            {%- endfor %}

            {%- match jni_method_kind %}
            {%- when JniMethodKind::Function %}
            let uniffi_return = {{ callable.fully_qualified_name_rs }}(
                {%- for arg in callable.arguments %}
                {{ arg.pass_to_rust_fn(format!("uniffi_arg_lifted_{}", arg.index)) }},
                {%- endfor %}
            );
            {%- when JniMethodKind::Method %}
            let uniffi_return = uniffi_arg_lifted_0.{{ callable.name_rs() }}(
                {%- for arg in callable.arguments %}
                {{ arg.pass_to_rust_fn(format!("uniffi_arg_lifted_{}", arg.index)) }},
                {%- endfor %}
            );
            {%- when JniMethodKind::TraitMethodDisplayFmt %}
            {%- let self_type = callable.receiver.as_ref().unwrap().ty.type_rs %}
            uniffi::deps::static_assertions::assert_impl_all!({{ self_type }}: ::std::fmt::Display);
            let uniffi_return = format!("{uniffi_arg_lifted_0}");
            {%- when JniMethodKind::TraitMethodDebugFmt %}
            {%- let self_type = callable.receiver.as_ref().unwrap().ty.type_rs %}
            uniffi::deps::static_assertions::assert_impl_all!({{ self_type }}: ::std::fmt::Debug);
            let uniffi_return = format!("{uniffi_arg_lifted_0:?}");
            {%- when JniMethodKind::TraitMethodEqEq %}
            {%- let self_type = callable.receiver.as_ref().unwrap().ty.type_rs %}
            uniffi::deps::static_assertions::assert_impl_all!({{ self_type }}: ::std::cmp::PartialEq);
            let uniffi_return = ::std::cmp::PartialEq::eq(&uniffi_arg_lifted_0, &uniffi_arg_lifted_1);
            {%- when JniMethodKind::TraitMethodEqNe %}
            {%- let self_type = callable.receiver.as_ref().unwrap().ty.type_rs %}
            uniffi::deps::static_assertions::assert_impl_all!({{ self_type }}: ::std::cmp::PartialEq);
            let uniffi_return = ::std::cmp::PartialEq::ne(&uniffi_arg_lifted_0, &uniffi_arg_lifted_1);
            {%- when JniMethodKind::TraitMethodHashHash %}
            {%- let self_type = callable.receiver.as_ref().unwrap().ty.type_rs %}
            uniffi::deps::static_assertions::assert_impl_all!({{ self_type }}: ::std::hash::Hash);
            let mut uniffi_hasher = ::std::collections::hash_map::DefaultHasher::new();
            ::std::hash::Hash::hash(&uniffi_arg_lifted_0, &mut uniffi_hasher);
            let uniffi_return =  ::std::hash::Hasher::finish(&uniffi_hasher);
            {%- when JniMethodKind::TraitMethodOrdCmp %}
            {%- let self_type = callable.receiver.as_ref().unwrap().ty.type_rs %}
            uniffi::deps::static_assertions::assert_impl_all!({{ self_type }}: ::std::cmp::Ord);
            let uniffi_return = ::std::cmp::Ord::cmp(&uniffi_arg_lifted_0, &uniffi_arg_lifted_1) as i8;
            {%- endmatch %}

            {%- if let Some(throws_type) = callable.throws_type() %}
            let uniffi_return = match uniffi_return {
                uniffi::Result::Ok(v) => v,
                uniffi::Result::Err(uniffi_err) => {
                    let uniffi_err_deconstructed = {{ throws_type.lower_fn_rs() }}(uniffi_env, uniffi_err)?;
                    let uniffi_err_obj = {{ package.lift_kt_from_rust_var(throws_type) }}.call_object(
                        uniffi_env,
                        [
                            {%- for (var, ffi_type) in throws_type.ffi_values_rs("uniffi_err_deconstructed") %}
                            uniffi_jni::jvalue {
                                {{ ffi_type.jvalue_field() }}: {{ var }},
                            },
                            {%- endfor %}
                        ]
                    ).to_anyhow_result(uniffi_env, "{{ throws_type.lift_fn_kt() }}")?;
                    if ((**uniffi_env).v1_4.Throw)(uniffi_env, uniffi_err_obj) != 0 {
                        uniffi::deps::anyhow::bail!("Failed to throw exception for {{ jni_method_name }}");
                    }
                    return uniffi::Result::Ok(::std::default::Default::default());
                }
            };
            {%- endif %}

            {%- match callable.return_ffi() %}
            {%- when ReturnFfi::Primitive { type_node, .. } %}
            uniffi::Result::Ok({{ type_node.lower_fn_rs() }}(uniffi_env, uniffi_return)?)

            {%- when ReturnFfi::Deconstruct { type_node, ffi_types } %}
            let uniffi_return_deconstructed = {{ type_node.lower_fn_rs() }}(uniffi_env, uniffi_return)?;
            let uniffi_return_obj = {{ package.lift_kt_from_rust_var(type_node) }}.call_object(
                uniffi_env,
                [
                    {%- for ffi_type in ffi_types %}
                    uniffi_jni::jvalue {
                        {{ ffi_type.jvalue_field() }}: uniffi_return_deconstructed.{{ loop.index0 }},
                    },
                    {%- endfor %}
                ]
            ).to_anyhow_result(uniffi_env, "{{ type_node.lift_fn_kt() }}")?;
            uniffi::Result::Ok(uniffi_return_obj)
            {%- when ReturnFfi::Void %}
            uniffi::Result::Ok(())
            {% endmatch %}
        })
    }
}

{% else %}
#[unsafe(no_mangle)]
unsafe extern "system" fn Java_{{ package.jni_symbol_name() }}_uniffi_Scaffolding_{{ jni_method_name }}(
    uniffi_env: *mut uniffi_jni::JNIEnv,
    _: *mut uniffi_jni::jclass,
    {%- for ffi_arg in callable.ffi_arguments_including_receiver() %}
    {{ ffi_arg.name_rs() }}: {{ ffi_arg.ty.type_rs() }},
    {%- endfor %}
) -> i64 {
    uniffi::trace!("Calling {{ callable.name }}");
    unsafe {
        uniffi_jni::rust_call_with_env(uniffi_env, |uniffi_env| {
            {%- if let Some(args_buffer) = callable.args_buffer %}
            // There are too many arguments to pass them directly, so some are packed in a FFI buffer.
            // Read those before handling any errors, this way the buffer is always freed.
            let (uniffi_args_ptr, uniffi_args_capacity) = uniffi_jni::lift_buffer(uniffi_env, {{ args_buffer.ffi_arg.name_rs() }})?;
            {%- for arg in callable.arguments_including_receiver() %}
            {%- if let ArgumentFfi::Buffer { offset } = arg.ffi %}
            let uniffi_lift_result_{{ arg.index }} = {{ arg.ty.read_fn_rs() }}(uniffi_args_ptr.add({{ offset }}));
            {%- endif %}
            {%- endfor %}
            uniffi::ffibuffer::free(uniffi_args_ptr, uniffi_args_capacity);
            {%- endif %}
            {%- for arg in callable.arguments_including_receiver() %}
            {%- if !arg.uses_buffer() %}
            let uniffi_lift_result_{{ arg.index }} = {{ arg.lift_fn_rs() }}(
                uniffi_env,
                {%- for ffi_arg in arg.ffi_args() %}
                {{ ffi_arg.name_rs() }},
                {%- endfor %}
            );
            {%- endif %}
            let uniffi_arg_lifted_{{ loop.index0 }} = match uniffi_lift_result_{{ loop.index0 }} {
                Ok(v) => v,
                Err(uniffi_err) => {
                    {%- if let Some(throws_type) = callable.throws_type() %}
                    // If we can, downcast the anyhow error the callable error type and throw that.
                    let uniffi_err = uniffi_err.downcast::<{{ throws_type.type_rs }}>()?;
                    let uniffi_err_deconstructed = {{ throws_type.lower_fn_rs() }}(uniffi_env, uniffi_err)?;
                    let uniffi_err_obj = {{ package.lift_kt_from_rust_var(throws_type) }}.call_object(
                        uniffi_env,
                        [
                            {%- for (var, ffi_type) in throws_type.ffi_values_rs("uniffi_err_deconstructed") %}
                            uniffi_jni::jvalue {
                                {{ ffi_type.jvalue_field() }}: {{ var }},
                            },
                            {%- endfor %}
                        ]
                    ).to_anyhow_result(uniffi_env, "{{ throws_type.lift_fn_kt() }}")?;
                    if ((**uniffi_env).v1_4.Throw)(uniffi_env, uniffi_err_obj) != 0 {
                        uniffi::deps::anyhow::bail!("Failed to throw exception for {{ jni_method_name }}");
                    }
                    return uniffi::Result::Ok(::std::default::Default::default());
                    {%- else %}
                    return Err(uniffi_err);
                    {%- endif %}
                }
            };
            {%- endfor %}

            let uniffi_future = async move {
                {%- if !callable.has_receiver() %}
                {{ callable.fully_qualified_name_rs }}(
                    {%- for arg in callable.arguments %}
                    uniffi_arg_lifted_{{ arg.index }},
                    {%- endfor %}
                ).await
                {%- else %}
                uniffi_arg_lifted_0.{{ callable.name_rs() }}(
                    {%- for arg in callable.arguments %}
                    uniffi_arg_lifted_{{ arg.index }},
                    {%- endfor %}
                ).await
                {%- endif %}
            };
            Ok(UniffiRustFuture::<{{ callable.result.return_type_rs() }}>::new(uniffi_future).into_handle())
        })
    }
}
{% endif %}
