/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! # Basic typesystem for defining a component interface.
//!
//! This module provides the "API-level" typesystem of a UniFFI Rust Component, that is,
//! the types provided by the Rust implementation and consumed callers of the foreign language
//! bindings. Think "objects" and "enums" and "records".
//!
//! The [`Type`] enum represents high-level types that would appear in the public API of
//! a component, such as enums and records as well as primitives like ints and strings.
//! The Rust code that implements a component, and the foreign language bindings that consume it,
//! will both typically deal with such types as their core concern.
//!
//! As a developer working on UniFFI itself, you're likely to spend a fair bit of time thinking
//! about how these API-level types map into the lower-level types of the FFI layer as represented
//! by the [`ffi::FfiType`](super::ffi::FfiType) enum, but that's a detail that is invisible to end users.

use crate::{crate_name, Checksum};
use uniffi_pipeline::{MapNode, Node};

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Checksum, Ord, PartialOrd, Node, MapNode)]
pub enum ObjectImpl {
    // A single Rust type
    Struct,
    // A trait, with the kind controlling who can export implementations
    Trait(TraitKind),
}

/// Controls who can provide implementations of an exported trait
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Checksum, Ord, PartialOrd, Node, MapNode)]
pub enum TraitKind {
    /// Only Rust types implement this trait
    RustOnly,
    /// Both Rust and foreign types can implement this trait
    Both,
    /// Only foreign types implement this trait (Arc-based)
    ForeignOnly,
}

impl ObjectImpl {
    /// Return the fully qualified name which should be used by Rust code for
    /// an object with the given name.
    /// Includes `r#`, traits get a leading `dyn`. If we ever supported associated types, then
    /// this would also include them.
    pub fn rust_name_for(&self, name: &str) -> String {
        if self.is_trait_interface() {
            format!("dyn r#{name}")
        } else {
            format!("r#{name}")
        }
    }

    pub fn is_trait_interface(&self) -> bool {
        matches!(self, Self::Trait(_))
    }

    pub fn has_callback_interface(&self) -> bool {
        matches!(self, Self::Trait(TraitKind::Both | TraitKind::ForeignOnly))
    }

    pub fn has_struct(&self) -> bool {
        matches!(self, Self::Struct)
    }
}

impl TraitKind {
    /// True if foreign code can implement this trait
    pub fn has_foreign(&self) -> bool {
        matches!(self, Self::Both | Self::ForeignOnly)
    }

    /// True if Rust code can implement this trait
    pub fn has_rust(&self) -> bool {
        matches!(self, Self::RustOnly | Self::Both)
    }
}

/// Represents all the different high-level types that can be used in a component interface.
/// At this level we identify user-defined types by name, without knowing any details
/// of their internal structure apart from what type of thing they are (record, enum, etc).
#[derive(Debug, Clone, Eq, PartialEq, Checksum, Ord, PartialOrd)]
pub enum Type {
    // Primitive types.
    UInt8,
    Int8,
    UInt16,
    Int16,
    UInt32,
    Int32,
    UInt64,
    Int64,
    Float32,
    Float64,
    Boolean,
    String,
    Bytes,
    Timestamp,
    Duration,
    Object {
        // The module path to the object
        module_path: String,
        // The name in the "type universe"
        name: String,
        // How the object is implemented.
        imp: ObjectImpl,
    },
    // Types defined in the component API, each of which has a string name.
    Record {
        module_path: String,
        name: String,
    },
    Enum {
        module_path: String,
        name: String,
    },
    CallbackInterface {
        module_path: String,
        name: String,
    },
    /// Used for a Box<T> type.
    /// This only matters for scaffolding generation.
    /// Bindings can ignore this and just use the inner type.
    Box {
        inner_type: Box<Type>,
    },
    Optional {
        inner_type: Box<Type>,
    },
    Sequence {
        inner_type: Box<Type>,
    },
    Map {
        key_type: Box<Type>,
        value_type: Box<Type>,
    },
    Set {
        inner_type: Box<Type>,
    },
    // Custom type on the scaffolding side
    Custom {
        module_path: String,
        name: String,
        builtin: Box<Type>,
    },
}

impl Type {
    // iterate over all types contained in the type, *including self*.
    pub fn iter_types(&self) -> TypeIterator<'_> {
        Box::new(std::iter::once(self).chain(self.iter_nested_types()))
    }

    // iterate over all types contained in the type but *not including self*.
    pub fn iter_nested_types(&self) -> TypeIterator<'_> {
        match self {
            Type::Optional { inner_type }
            | Type::Sequence { inner_type }
            | Type::Set { inner_type }
            | Type::Box { inner_type } => inner_type.iter_types(),
            Type::Map {
                key_type,
                value_type,
            } => Box::new(key_type.iter_types().chain(value_type.iter_types())),
            Type::Custom { builtin, .. } => builtin.iter_types(),
            _ => Box::new(std::iter::empty()),
        }
    }

    pub fn name(&self) -> Option<&str> {
        match self {
            Type::Object { name, .. } => Some(name),
            Type::Record { name, .. } => Some(name),
            Type::Enum { name, .. } => Some(name),
            Type::Custom { name, .. } => Some(name),
            Type::CallbackInterface { name, .. } => Some(name),
            _ => None,
        }
    }

    pub fn module_path(&self) -> Option<&str> {
        match self {
            Type::Object { module_path, .. } => Some(module_path),
            Type::Record { module_path, .. } => Some(module_path),
            Type::Enum { module_path, .. } => Some(module_path),
            Type::Custom { module_path, .. } => Some(module_path),
            Type::CallbackInterface { module_path, .. } => Some(module_path),
            _ => None,
        }
    }

    pub fn crate_name(&self) -> Option<&str> {
        self.module_path().map(crate_name)
    }

    fn rename(&mut self, new_name: String) {
        match self {
            Type::Object { name, .. } => *name = new_name,
            Type::Record { name, .. } => *name = new_name,
            Type::Enum { name, .. } => *name = new_name,
            Type::Custom { name, .. } => *name = new_name,
            Type::CallbackInterface { name, .. } => *name = new_name,
            _ => {}
        }
    }

    /// Renames this type and the types nested in it.
    ///
    /// `name_transformer` is called with the module path and the name of each
    /// named type, so that a nested type from another crate is renamed by the
    /// rules of the crate that defines it.
    pub fn rename_recursive(&mut self, name_transformer: &impl Fn(&str, &str) -> String) {
        // Rename the current type if it has a name. Types have either both a module path and a
        // name or neither, so this doesn't skip any named types.
        if let (Some(module_path), Some(name)) = (self.module_path(), self.name()) {
            self.rename(name_transformer(module_path, name));
        }

        // Recursively rename nested types
        match self {
            Type::Optional { inner_type }
            | Type::Sequence { inner_type }
            | Type::Set { inner_type }
            | Type::Box { inner_type } => {
                inner_type.rename_recursive(name_transformer);
            }
            Type::Map {
                key_type,
                value_type,
                ..
            } => {
                key_type.rename_recursive(name_transformer);
                value_type.rename_recursive(name_transformer);
            }
            Type::Custom { builtin, .. } => {
                builtin.rename_recursive(name_transformer);
            }
            _ => {}
        }
    }
}

// A trait so various things can turn into a type.
pub trait AsType: ::core::fmt::Debug {
    fn as_type(&self) -> Type;
}

impl AsType for Type {
    fn as_type(&self) -> Type {
        self.clone()
    }
}

// Needed to handle &&Type and &&&Type values, which we sometimes end up with in the template code
impl<T, C> AsType for T
where
    T: std::ops::Deref<Target = C> + std::fmt::Debug,
    C: AsType,
{
    fn as_type(&self) -> Type {
        self.deref().as_type()
    }
}

/// An abstract type for an iterator over &Type references.
///
/// Ideally we would not need to name this type explicitly, and could just
/// use an `impl Iterator<Item = &Type>` on any method that yields types.
pub type TypeIterator<'a> = Box<dyn Iterator<Item = &'a Type> + 'a>;

/// How a value is passed to a function or method.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Checksum, MapNode, Node)]
pub enum PassBy {
    /// T
    Value,
    /// &T
    Ref { is_arc: bool },
    /// &mut T
    MutRef,
}

impl PassBy {
    /// Generate a PassBy::Ref value when we don't care about the `is_arc` part
    ///
    /// This will produce the correct results in most cases
    /// since `is_arc` doesn't affect bindings generation at all
    ///
    /// The only time we need to specify `is_arc` is if the value could be used by crates
    /// like `uniffi-bindgen-kotlin-jni` that generated scaffolding from the metadata.
    ///
    pub fn ref_() -> Self {
        Self::Ref { is_arc: false }
    }

    /// True for any borrow, mutable or not. This is the predicate that replaces
    /// the old `by_ref` flag, which was always set alongside `by_mut_ref`.
    pub fn is_borrowed(&self) -> bool {
        matches!(self, Self::Ref { .. } | Self::MutRef)
    }

    /// True only for `&mut [u8]` / `[ByMutRef] bytes`. Implies
    /// [`Self::is_borrowed`]. For a shared-borrow-only check, compare against
    /// `PassBy::Ref` directly.
    pub fn is_mut_ref(&self) -> bool {
        matches!(self, Self::MutRef)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_by_predicates() {
        // `is_borrowed` covers both borrow kinds; `is_mut_ref` narrows to the
        // mutable one. Callers that mean "any borrow" want the former.
        for (pass_by, borrowed, is_mut_ref) in [
            (PassBy::Value, false, false),
            (PassBy::Ref { is_arc: false }, true, false),
            (PassBy::Ref { is_arc: true }, true, false),
            (PassBy::MutRef, true, true),
        ] {
            assert_eq!(pass_by.is_borrowed(), borrowed, "is_borrowed {pass_by:?}");
            assert_eq!(pass_by.is_mut_ref(), is_mut_ref, "is_mut_ref {pass_by:?}");
            // A mutable borrow is always a borrow.
            assert!(!pass_by.is_mut_ref() || pass_by.is_borrowed());
        }
    }

    #[test]
    fn rename_recursive_renames_through_box() {
        // A `Box<T>` should be transparent to renaming, just like `Optional`,
        // `Sequence` and `Set` already are: the inner named type still needs
        // its name transformed.
        let mut ty = Type::Box {
            inner_type: Box::new(Type::Record {
                module_path: "test_crate".to_string(),
                name: "Leaf".to_string(),
            }),
        };
        ty.rename_recursive(&|_, name| name.to_uppercase());
        assert_eq!(
            ty,
            Type::Box {
                inner_type: Box::new(Type::Record {
                    module_path: "test_crate".to_string(),
                    name: "LEAF".to_string(),
                })
            }
        );
    }

    #[test]
    fn rename_recursive_renames_through_optional_box() {
        // `Option<Box<T>>` combines both wrappers; both need to be
        // transparent for the inner rename to take effect.
        let mut ty = Type::Optional {
            inner_type: Box::new(Type::Box {
                inner_type: Box::new(Type::Record {
                    module_path: "test_crate".to_string(),
                    name: "Leaf".to_string(),
                }),
            }),
        };
        ty.rename_recursive(&|_, name| name.to_uppercase());
        assert_eq!(
            ty,
            Type::Optional {
                inner_type: Box::new(Type::Box {
                    inner_type: Box::new(Type::Record {
                        module_path: "test_crate".to_string(),
                        name: "LEAF".to_string(),
                    })
                })
            }
        );
    }

    #[test]
    fn test_iter_types_looks_inside_box() {
        let ty = Type::Box {
            inner_type: Box::new(Type::Sequence {
                inner_type: Box::new(Type::UInt32),
            }),
        };
        assert!(ty.iter_types().any(|t| *t == Type::UInt32));
    }
}
