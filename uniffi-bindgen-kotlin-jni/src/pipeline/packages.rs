/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use super::*;

pub fn map_namespace(input: general::Namespace, context: &Context) -> Result<Package> {
    let mut context = context.clone();
    context.update_from_namespace(&input);
    let config = context.config()?.clone();
    let has_async_fns = input.has_descendant(|callable: &general::Callable| callable.is_async());
    let imports = config
        .custom_types
        .values()
        .flat_map(|c| c.imports.clone())
        .flatten()
        .chain(has_async_fns.then(|| "kotlinx.coroutines.launch".into()))
        .collect();

    let interfaces = map_interfaces(&input.type_definitions, &context)?;
    Ok(Package {
        name: context.package_name_for_namespace(&input.name)?.to_string(),
        crate_name: input.name,
        config,
        functions: input.functions.map_node(&context)?,
        type_definitions: input.type_definitions.map_node(&context)?,
        interfaces,
        imports,
    })
}

pub fn map_interfaces(
    type_defs: &[general::TypeDefinition],
    context: &Context,
) -> Result<Vec<Interface>> {
    type_defs
        .iter()
        .filter_map(|type_def| match type_def {
            general::TypeDefinition::Interface(int) => {
                Some(interfaces::map_interface(int, context))
            }
            general::TypeDefinition::CallbackInterface(cbi) => {
                Some(callbacks::interface_for_callback_interface(cbi, context))
            }
            _ => None,
        })
        .collect()
}

impl Package {
    pub fn name_rs(&self) -> String {
        names::escape_rust(&self.crate_name)
    }

    pub fn jni_symbol_name(&self) -> String {
        self.name.replace("_", "_1").replace(".", "_")
    }

    pub fn jni_path(&self) -> String {
        self.name.replace(".", "/")
    }

    pub fn is_empty(&self) -> bool {
        self.functions.is_empty()
            && self.interfaces.is_empty()
            && !self
                .type_definitions
                .iter()
                .any(|t| !matches!(t, TypeDefinition::External(_)))
    }

    /// JNI methods to define/export from Rust
    ///
    /// Generates a list of (jni_method_name, callable) pairs.
    pub fn jni_methods(&self) -> impl Iterator<Item = (&str, JniMethodKind, &Callable)> {
        let functions = self.functions.iter().map(|f| {
            (
                f.jni_method_name.as_str(),
                JniMethodKind::Function,
                &f.callable,
            )
        });
        let methods = self.methods().map(|m| {
            (
                m.jni_method_name.as_str(),
                JniMethodKind::Method,
                &m.callable,
            )
        });
        let constructors = self.classes().flat_map(|c| {
            c.constructors.iter().map(|c| {
                (
                    c.jni_method_name.as_str(),
                    JniMethodKind::Function,
                    &c.callable,
                )
            })
        });
        let trait_methods = self
            .uniffi_trait_methods()
            .flat_map(UniffiTraitMethods::jni_methods);

        functions
            .chain(methods)
            .chain(constructors)
            .chain(trait_methods)
    }

    pub fn cached_static_method_vars<'a>(&'a self) -> impl IntoIterator<Item = String> + 'a {
        let mut callback_vars = vec![];
        self.visit(|cbi: &CallbackInterface| {
            for meth in cbi.methods.iter() {
                callback_vars.push(meth.static_var_rs());
            }
            callback_vars.push(cbi.free_fn_static_var_rs());
        });

        // CachedStaticMethod variables for Kotlin lift functions to initialize.
        // The same type may have multiple lift functions in different packages,
        // but they all work the same.
        // We'll use the lift function from the first `uniffi` package that calls the `initialize().
        let lift_kt_from_rust_vars = self
            .type_definitions
            .iter()
            .map(TypeDefinition::type_node)
            .filter(|type_node| type_node.rust_calls_lift_kt)
            .map(TypeNode::lift_kt_from_rust_var);

        callback_vars.into_iter().chain(lift_kt_from_rust_vars)
    }

    /// Methods for classes, records and enums
    pub fn methods(&self) -> impl Iterator<Item = &Method> {
        self.type_definitions
            .iter()
            .flat_map(|type_def| match type_def {
                TypeDefinition::Class(c) => c.methods.as_slice(),
                TypeDefinition::Record(r) => r.methods.as_slice(),
                TypeDefinition::Enum(e) => e.methods.as_slice(),
                _ => &[],
            })
    }

    pub fn classes(&self) -> impl Iterator<Item = &Class> {
        self.type_definitions
            .iter()
            .filter_map(|type_def| match type_def {
                TypeDefinition::Class(cls) => Some(cls),
                _ => None,
            })
    }

    pub fn callback_interfaces(&self) -> impl Iterator<Item = &CallbackInterface> {
        self.type_definitions.iter().filter_map(|def| match def {
            TypeDefinition::Class(cls) => cls.callback_interface.as_ref(),
            TypeDefinition::CallbackInterface(cbi) => Some(cbi),
            _ => None,
        })
    }

    pub fn boxes(&self) -> impl Iterator<Item = &BoxedType> {
        self.type_definitions
            .iter()
            .filter_map(|type_def| match type_def {
                TypeDefinition::Box(b) => Some(b),
                _ => None,
            })
    }

    pub fn uniffi_trait_methods(&self) -> impl Iterator<Item = &UniffiTraitMethods> {
        self.type_definitions
            .iter()
            .filter_map(|type_def| match type_def {
                TypeDefinition::Class(c) => Some(&c.uniffi_trait_methods),
                TypeDefinition::Record(r) => Some(&r.uniffi_trait_methods),
                TypeDefinition::Enum(e) => Some(&e.uniffi_trait_methods),
                _ => None,
            })
    }

    pub fn rust_async_callable_results(&self) -> impl Iterator<Item = &CallableResult> {
        self.iter_callable_results_that_match(|c| c.is_for_rust_function() && c.is_async)
    }

    pub fn kotlin_sync_callable_results(&self) -> impl Iterator<Item = &CallableResult> {
        self.iter_callable_results_that_match(|c| c.is_for_kotlin_function() && !c.is_async)
    }

    pub fn kotlin_async_callable_results(&self) -> impl Iterator<Item = &CallableResult> {
        self.iter_callable_results_that_match(|c| c.is_for_kotlin_function() && c.is_async)
    }

    fn iter_callable_results_that_match(
        &self,
        filter: impl Fn(&Callable) -> bool,
    ) -> impl Iterator<Item = &CallableResult> {
        let mut seen = HashSet::new();
        let mut results = vec![];
        self.visit(|callable: &Callable| {
            if filter(callable) && seen.insert(callable.result.id()) {
                results.push(&callable.result);
            }
        });
        results.into_iter()
    }
}
