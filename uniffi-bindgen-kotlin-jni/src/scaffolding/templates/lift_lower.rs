static {{ lift_var }}: uniffi_jni::CachedStaticMethod = uniffi_jni::CachedStaticMethod::new(
    &{{ scaffolding }},
    c"{{ type_node.lift_fn_kt() }}",
    c"{{ type_node.lift_fn_jni_signature() }}",
);
