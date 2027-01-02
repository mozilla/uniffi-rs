/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::BTreeSet;

use indexmap::IndexSet;

pub use super::*;

pub fn map_namespace(namespace: general::Namespace, context: &Context) -> Result<Module> {
    let mut child_context = context.clone();
    let context = &mut child_context;
    context.update_from_namespace(&namespace)?;
    frozen::validate_namespace(&namespace, context.config()?)?;
    let has_async_fns =
        namespace.has_descendant(|callable: &general::Callable| callable.is_async());

    let mut module = Module {
        cdylib_name: context.cdylib()?,
        checksum_mode: context.checksum_mode()?.clone(),
        has_async_fns,
        has_callback_interface: namespace.has_descendant(|_: &general::CallbackInterface| true),
        has_async_callback_method: has_async_callback_method(&namespace),
        imports: module_imports(&namespace, context, has_async_fns)?,
        exported_names: vec![],
        name: context.module_name(&namespace.name)?.to_string(),
        crate_name: namespace.crate_name.map_node(context)?,
        docstring: namespace.docstring.map_node(context)?,
        functions: namespace.functions.map_node(context)?,
        type_definitions: namespace.type_definitions.map_node(context)?,
        ffi_definitions: namespace.ffi_definitions.map_node(context)?,
        checksums: namespace.checksums.map_node(context)?,
        ffi_rustbuffer_alloc: namespace.ffi_rustbuffer_alloc,
        ffi_rustbuffer_from_bytes: namespace.ffi_rustbuffer_from_bytes,
        ffi_rustbuffer_free: namespace.ffi_rustbuffer_free,
        ffi_rustbuffer_reserve: namespace.ffi_rustbuffer_reserve,
        ffi_uniffi_contract_version: namespace.ffi_uniffi_contract_version,
        correct_contract_version: namespace.correct_contract_version,
        builtin_types: context.builtin_types()?,
    };
    // Generate exported names after mapping everything else.  This way we're sure all the renames
    // have taken effect.
    let mut exported_names = vec!["InternalError".to_string()];
    module.visit(|e: &Enum| exported_names.push(e.name.clone()));
    module.visit(|r: &Record| exported_names.push(r.name.clone()));
    module.visit(|f: &Function| exported_names.push(f.callable.name.clone()));
    module.visit(|i: &Interface| {
        exported_names.push(i.name.clone());
        exported_names.push(i.protocol.name.clone());
    });
    module.visit(|c: &CallbackInterface| exported_names.push(c.protocol.name.clone()));
    module.visit(|c: &CustomType| exported_names.push(c.name.clone()));
    module.exported_names = exported_names;
    Ok(module)
}

fn has_async_callback_method(namespace: &general::Namespace) -> bool {
    let callback_interface_async = namespace.has_descendant(|cbi: &general::CallbackInterface| {
        cbi.has_descendant(|callable: &general::Callable| callable.is_async())
    });
    let trait_interface_async = namespace.has_descendant(|int: &general::Interface| {
        int.imp.has_callback_interface()
            && int.has_descendant(|callable: &general::Callable| callable.is_async())
    });
    callback_interface_async || trait_interface_async
}

/// Modules that the generated code always imports.
///
/// These are rendered with the other imports so that a custom type config that lists one of them
/// doesn't import it twice. They're written first, so that a config import like
/// `"arrow as datetime"` still comes after `import datetime` and isn't overridden by it.
const BASE_IMPORTS: &[&str] = &[
    "os",
    "sys",
    "ctypes",
    "enum",
    "struct",
    "contextlib",
    "datetime",
    "threading",
    "itertools",
    "traceback",
    "typing",
    "platform",
];

fn module_imports(
    namespace: &general::Namespace,
    context: &Context,
    has_async_fns: bool,
) -> Result<Vec<String>> {
    let config = context.config()?;
    let base_imports = BASE_IMPORTS
        .iter()
        .copied()
        .chain(has_async_fns.then_some("asyncio"))
        .map(str::to_string);
    let config_imports = config
        .custom_types
        .values()
        .flat_map(|custom_type_config| custom_type_config.imports.iter().flatten().cloned());

    let mut type_namespaces = BTreeSet::<String>::default();
    namespace.visit(|ty: &Type| {
        if let Some(namespace) = ty.namespace() {
            type_namespaces.insert(namespace.to_string());
        }
    });
    // Don't try to import the current module
    type_namespaces.remove(&namespace.name);

    let external_packages_imports = type_namespaces
        .iter()
        .map(|namespace| {
            let module_name = context.module_name(namespace)?;
            Ok(match config.external_packages.get(namespace.as_str()) {
                // No configuration, use the module name as a relative import
                None => format!(".{module_name}"),
                // Empty string, use the module name as an absolute import
                Some(value) if value.is_empty() => module_name.to_string(),
                // Package name for configuration, use that name
                Some(package_name) => package_name.clone(),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    // Collect into an `IndexSet` to de-dup while keeping the order. Python imports are statements
    // that run in order, so sorting them could change what an aliased import refers to.
    Ok(base_imports
        .chain(config_imports)
        .chain(external_packages_imports)
        .collect::<IndexSet<_>>()
        .into_iter()
        .collect())
}
