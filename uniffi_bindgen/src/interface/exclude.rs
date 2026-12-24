/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Exclude CI items based on the TOML configuration.

use std::collections::HashSet;

use anyhow::{bail, Result};

use crate::interface::{AsType, ComponentInterface, Constructor, Function, Method, TypeUniverse};

pub fn apply_exclusions(ci: &mut ComponentInterface, exclusions: &[String]) -> Result<()> {
    let exclusions: HashSet<&str> = exclusions.iter().map(String::as_str).collect();

    remove_functions(&exclusions, &mut ci.functions);
    remove_type_definitions(&exclusions, &mut ci.records, &mut ci.types);
    remove_type_definitions(&exclusions, &mut ci.enums, &mut ci.types);
    remove_type_definitions(&exclusions, &mut ci.objects, &mut ci.types);
    remove_type_definitions(&exclusions, &mut ci.callback_interfaces, &mut ci.types);

    for o in ci.objects.iter_mut() {
        remove_constructors(&exclusions, &o.name, &mut o.constructors);
        if o.has_callback_interface() {
            check_vtable_methods(&exclusions, &o.name, &o.methods)?;
        } else {
            remove_methods(&exclusions, &o.name, &mut o.methods);
        }
    }
    for rec in ci.records.iter_mut() {
        remove_constructors(&exclusions, &rec.name, &mut rec.constructors);
        remove_methods(&exclusions, &rec.name, &mut rec.methods);
    }
    for en in ci.enums.iter_mut() {
        remove_constructors(&exclusions, &en.name, &mut en.constructors);
        remove_methods(&exclusions, &en.name, &mut en.methods);
    }
    for cbi in ci.callback_interfaces.iter() {
        check_vtable_methods(&exclusions, &cbi.name, &cbi.methods)?;
    }
    Ok(())
}

fn remove_functions(excludes: &HashSet<&str>, functions: &mut Vec<Function>) {
    functions.retain(|f| !excludes.contains(f.name.as_str()))
}

fn remove_type_definitions<T: AsType>(
    excludes: &HashSet<&str>,
    items: &mut Vec<T>,
    types: &mut TypeUniverse,
) {
    let mut removed_type_names = HashSet::new();
    items.retain(|ty| {
        let ty = ty.as_type();
        let Some(name) = ty.name() else {
            return true;
        };

        if excludes.contains(name) {
            removed_type_names.insert(name.to_string());
            false
        } else {
            true
        }
    });
    types
        .type_definitions
        .retain(|name, _| !removed_type_names.contains(name.as_str()));
    types.all_known_types.retain(|ty| match ty.name() {
        None => true,
        Some(name) => !removed_type_names.contains(name),
    });
}

fn remove_constructors(
    excludes: &HashSet<&str>,
    type_name: &str,
    constructors: &mut Vec<Constructor>,
) {
    constructors.retain(|cons| !excludes.contains(format!("{type_name}.{}", cons.name).as_str()));
}

fn remove_methods(excludes: &HashSet<&str>, type_name: &str, methods: &mut Vec<Method>) {
    methods.retain(|meth| !excludes.contains(format!("{type_name}.{}", meth.name).as_str()));
}

/// Check that no methods are excluded from a trait that can be implemented in the foreign language.
///
/// The bindings generate the vtable from the method list and it must match the Rust layout, so
/// these methods can't be removed.
fn check_vtable_methods(
    excludes: &HashSet<&str>,
    type_name: &str,
    methods: &[Method],
) -> Result<()> {
    for meth in methods {
        let key = format!("{type_name}.{}", meth.name);
        if excludes.contains(key.as_str()) {
            bail!(
                "Can't exclude `{key}`: foreign code can implement `{type_name}`, \
                 so the bindings must include all of its methods"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    const UDL: &str = r#"
        namespace test{};
        [Trait]
        interface RustTrait {
            u32 load();
            u32 delete();
            u32 save();
        };
        [Trait, WithForeign]
        interface ForeignTrait {
            u32 load();
            u32 delete();
            u32 save();
        };
        callback interface Callback {
            u32 load();
            u32 delete();
            u32 save();
        };
    "#;

    fn exclude(items: &[&str]) -> Result<ComponentInterface> {
        let mut ci = ComponentInterface::from_webidl(UDL, "crate_name").unwrap();
        let items: Vec<_> = items.iter().map(|s| s.to_string()).collect();
        apply_exclusions(&mut ci, &items)?;
        Ok(ci)
    }

    #[test]
    fn test_exclude_method() {
        let ci = exclude(&["RustTrait.delete"]).unwrap();
        let methods = ci.get_object_definition("RustTrait").unwrap().methods();
        let names: Vec<_> = methods.iter().map(|m| m.name()).collect();
        assert_eq!(names, ["load", "save"]);
    }

    #[test]
    fn test_exclude_vtable_method() {
        // Removing one of these would shift the methods after it in the vtable
        for name in ["ForeignTrait.delete", "Callback.delete"] {
            let err = exclude(&[name]).unwrap_err().to_string();
            assert!(err.contains(&format!("Can't exclude `{name}`")), "{err}");
        }
    }

    #[test]
    fn test_exclude_type_with_vtable() {
        // Excluding the whole type is fine, there's no vtable in that case
        let ci = exclude(&[
            "ForeignTrait",
            "ForeignTrait.delete",
            "Callback",
            "Callback.delete",
        ])
        .unwrap();
        assert!(ci.get_object_definition("ForeignTrait").is_none());
        assert!(ci.get_callback_interface_definition("Callback").is_none());
    }
}
