/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::{
    collections::{HashMap, HashSet},
    mem,
};

use proc_macro2::Span;
use syn::{
    ext::IdentExt, spanned::Spanned, AngleBracketedGenericArguments, GenericArgument, GenericParam,
    Generics, Ident, Path, PathArguments, TypeParamBound,
};
use uniffi_meta::{ObjectImpl, TraitKind};

use crate::{
    attrs::TraitExportType, files::FileId, paths::LookupCache, BuiltinItem, Error, ErrorContext,
    ErrorKind::*, Ir, Item, Namespace, RPath, Result,
};

#[derive(Debug, PartialEq, Eq)]
pub struct ArgType {
    pub ty: uniffi_meta::Type,
    pub pass_by: uniffi_meta::PassBy,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReturnType {
    pub ok: Option<uniffi_meta::Type>,
    pub err: Option<uniffi_meta::Type>,
    /// `true` when the return type was a boxed future (`Type::Future`), meaning the function
    /// is async even if it was not declared with the `async` keyword.
    pub is_async: bool,
}

pub struct SelfType {
    pub takes_self_by_arc: bool,
}

/// Type used in the exported interface
///
/// This is similar to `uniffi_meta::Type`, but it matches the Rust type system more closely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    // Primitive types.
    Unit,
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
    Str,
    SystemTime,
    Duration,
    // Types defined in the component API, each of which has a string name.
    Record {
        module_path: String,
        name: String,
    },
    Enum {
        module_path: String,
        name: String,
    },
    /// Type with `#[derive(uniffi::Object)]`
    Object {
        module_path: String,
        name: String,
    },
    /// Exported trait
    Trait {
        module_path: String,
        name: String,
        export_ty: TraitExportType,
    },
    // Structurally recursive types.
    Option(Box<Type>),
    Vec(Box<Type>),
    Arc(Box<Type>),
    Box(Box<Type>),
    /// `Pin<T>`
    Pin(Box<Type>),
    /// `dyn Future<Output = T>`, carrying the resolved `Output` type.
    ///
    /// Only meaningful as part of a `Pin<Box<dyn Future<Output = T>>>` return type, which
    /// [`RPath::resolve_return_type`] treats as an async function returning `T`.
    Future(Box<Type>),
    Slice(Box<Type>),
    HashMap(Box<Type>, Box<Type>),
    HashSet(Box<Type>),
    Result(Box<Type>, Box<Type>),
    // Custom type on the scaffolding side
    Custom {
        module_path: String,
        name: String,
        bridge_type: Box<Type>,
    },
    Ref {
        mutable: bool,
        ty: Box<Type>,
    },
    SelfTy,
    UnexpectedUniFFICallbackError,
    NonUniffi {
        // NonUniffi is currently only used for resolving custom types and there, module_id is
        // more useful than module_path
        module_id: usize,
        ident: Ident,
    },
    Udl(uniffi_meta::Type),
}

impl Type {
    pub fn is_self(&self) -> bool {
        matches!(self, Self::SelfTy)
    }

    /// If this is `Pin<Box<dyn Future<Output = T>>>`, return `T`
    pub fn pinned_boxed_future_output(&self) -> Option<&Type> {
        let Self::Pin(pinned) = self else {
            return None;
        };
        let Self::Box(boxed) = pinned.as_ref() else {
            return None;
        };
        match boxed.as_ref() {
            Self::Future(output) => Some(output),
            _ => None,
        }
    }

    pub fn try_into_uniffi_meta(
        self,
        source: FileId,
        span: Span,
        self_ty: Option<&uniffi_meta::Type>,
    ) -> Result<uniffi_meta::Type> {
        match self {
            Type::Unit => Err(Error::new(source, span, InvalidType)),
            Type::UInt8 => Ok(uniffi_meta::Type::UInt8),
            Type::Int8 => Ok(uniffi_meta::Type::Int8),
            Type::UInt16 => Ok(uniffi_meta::Type::UInt16),
            Type::Int16 => Ok(uniffi_meta::Type::Int16),
            Type::UInt32 => Ok(uniffi_meta::Type::UInt32),
            Type::Int32 => Ok(uniffi_meta::Type::Int32),
            Type::UInt64 => Ok(uniffi_meta::Type::UInt64),
            Type::Int64 => Ok(uniffi_meta::Type::Int64),
            Type::Float32 => Ok(uniffi_meta::Type::Float32),
            Type::Float64 => Ok(uniffi_meta::Type::Float64),
            Type::Boolean => Ok(uniffi_meta::Type::Boolean),
            Type::String => Ok(uniffi_meta::Type::String),
            Type::SystemTime => Ok(uniffi_meta::Type::Timestamp),
            Type::Duration => Ok(uniffi_meta::Type::Duration),
            Type::Record { module_path, name } => {
                Ok(uniffi_meta::Type::Record { module_path, name })
            }
            Type::Enum { module_path, name } => Ok(uniffi_meta::Type::Enum { module_path, name }),
            Type::Option(inner) => Ok(uniffi_meta::Type::Optional {
                inner_type: Box::new((*inner).try_into_uniffi_meta(source, span, self_ty)?),
            }),
            Type::Vec(inner) if matches!(*inner, Type::UInt8) => Ok(uniffi_meta::Type::Bytes),
            Type::Vec(inner) => Ok(uniffi_meta::Type::Sequence {
                inner_type: Box::new((*inner).try_into_uniffi_meta(source, span, self_ty)?),
            }),
            Type::HashMap(key, value) => Ok(uniffi_meta::Type::Map {
                key_type: Box::new((*key).try_into_uniffi_meta(source, span, self_ty)?),
                value_type: Box::new((*value).try_into_uniffi_meta(source, span, self_ty)?),
            }),
            Type::HashSet(key) => Ok(uniffi_meta::Type::Set {
                inner_type: Box::new((*key).try_into_uniffi_meta(source, span, self_ty)?),
            }),
            Type::Object { module_path, name } => Ok(uniffi_meta::Type::Object {
                module_path,
                name,
                imp: uniffi_meta::ObjectImpl::Struct,
            }),
            Type::Arc(inner) => match *inner {
                Type::Object { module_path, name } => Ok(uniffi_meta::Type::Object {
                    module_path,
                    name,
                    imp: uniffi_meta::ObjectImpl::Struct,
                }),
                Type::Trait {
                    module_path,
                    name,
                    export_ty,
                } if export_ty.is_trait() => Ok(trait_to_uniffi_meta(module_path, name, export_ty)),
                Type::SelfTy => {
                    if let Some(self_ty) = self_ty {
                        Ok(self_ty.clone())
                    } else {
                        Err(Error::new(source, span, InvalidType))
                    }
                }
                Type::Udl(ty) => Ok(ty),
                _ => Err(Error::new(source, span, InvalidType)),
            },
            Type::Box(inner) => match *inner {
                Type::Trait {
                    module_path,
                    name,
                    export_ty: TraitExportType::CallbackInterface,
                } => Ok(uniffi_meta::Type::CallbackInterface { module_path, name }),
                Type::Udl(uniffi_meta::Type::CallbackInterface { module_path, name }) => {
                    Ok(uniffi_meta::Type::CallbackInterface { module_path, name })
                }
                ty => Ok(uniffi_meta::Type::Box {
                    inner_type: Box::new(ty.try_into_uniffi_meta(source, span, self_ty)?),
                }),
            },
            Type::Custom {
                module_path,
                name,
                bridge_type,
                ..
            } => Ok(uniffi_meta::Type::Custom {
                module_path,
                name,
                builtin: Box::new((*bridge_type).try_into_uniffi_meta(source, span, self_ty)?),
            }),
            Type::SelfTy => {
                if let Some(self_ty) = self_ty {
                    Ok(self_ty.clone())
                } else {
                    Err(Error::new(source, span, InvalidType))
                }
            }
            Type::Udl(ty) => Ok(ty),
            _ => Err(Error::new(source, span, InvalidType)),
        }
    }
}

/// Extract the `T` from a `Future<Output = T>` trait-bound path (the last segment's
/// `Output = ...` associated-type binding).
fn future_output_arg(source: FileId, path: &Path) -> Result<&syn::Type> {
    let last_segment = path
        .segments
        .last()
        .ok_or_else(|| Error::new(source, path.span(), InvalidType))?;
    if let PathArguments::AngleBracketed(args) = &last_segment.arguments {
        for arg in &args.args {
            if let GenericArgument::AssocType(assoc) = arg {
                if assoc.ident == "Output" {
                    return Ok(&assoc.ty);
                }
            }
        }
    }
    // A `Future` bound without an `Output = ...` binding isn't something we can lower.
    Err(Error::new(source, last_segment.span(), InvalidType))
}

fn trait_to_uniffi_meta(
    module_path: String,
    name: String,
    export_ty: TraitExportType,
) -> uniffi_meta::Type {
    match export_ty {
        TraitExportType::TraitInterface(kind) => uniffi_meta::Type::Object {
            module_path,
            name,
            imp: uniffi_meta::ObjectImpl::Trait(kind),
        },
        TraitExportType::CallbackInterface => {
            uniffi_meta::Type::CallbackInterface { module_path, name }
        }
    }
}

impl<'ir> RPath<'ir> {
    /// Resolve a `syn::Type` at this path into a `uniffi_meta::Type`
    pub fn resolve_uniffi_meta_type(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        ty: &syn::Type,
        self_ty: Option<&uniffi_meta::Type>,
    ) -> Result<uniffi_meta::Type> {
        self.resolve_type(ir, cache, ty)?
            .try_into_uniffi_meta(self.file_id(), ty.span(), self_ty)
    }

    pub fn resolve_type(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        ty: &syn::Type,
    ) -> Result<Type> {
        self._resolve_type(ir, cache, ty, &mut ResolveTypeContext::new(self)?)
            .map_err(|e| e.context(self.file_id(), ty.span(), "while resolving type"))
    }

    pub fn resolve_arg(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        syn_ty: &syn::Type,
        self_ty: Option<&uniffi_meta::Type>,
    ) -> Result<ArgType> {
        Ok(match self.resolve_type(ir, cache, syn_ty)? {
            Type::Ref { mutable, ty } => match *ty {
                Type::Str => ArgType {
                    ty: uniffi_meta::Type::String,
                    pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
                },
                Type::Trait {
                    module_path,
                    name,
                    export_ty,
                } => ArgType {
                    ty: trait_to_uniffi_meta(module_path, name, export_ty),
                    pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
                },
                Type::Slice(inner) => {
                    let ty = Type::Vec(inner).try_into_uniffi_meta(
                        self.file_id(),
                        syn_ty.span(),
                        self_ty,
                    )?;
                    // `&mut` only carries mutation intent for `&mut [u8]` (which
                    // resolves to `Bytes`). Other `&mut [T]` slices are passed by
                    // value (copied), so flagging them would be misleading.
                    let by_mut_ref = mutable && matches!(ty, uniffi_meta::Type::Bytes);
                    let pass_by = if by_mut_ref {
                        uniffi_meta::PassBy::MutRef
                    } else {
                        uniffi_meta::PassBy::Ref { is_arc: false }
                    };
                    ArgType { ty, pass_by }
                }
                Type::Arc { .. } => ArgType {
                    ty: ty.try_into_uniffi_meta(self.file_id(), syn_ty.span(), self_ty)?,
                    pass_by: uniffi_meta::PassBy::Ref { is_arc: true },
                },
                ty => ArgType {
                    ty: ty.try_into_uniffi_meta(self.file_id(), syn_ty.span(), self_ty)?,
                    pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
                },
            },
            ty => ArgType {
                ty: ty.try_into_uniffi_meta(self.file_id(), syn_ty.span(), self_ty)?,
                pass_by: uniffi_meta::PassBy::Value,
            },
        })
    }

    pub fn resolve_return_type(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        syn_ty: &syn::Type,
        self_ty: Option<&uniffi_meta::Type>,
    ) -> Result<ReturnType> {
        // A `Pin<Box<dyn Future<Output = T>>>` return type (or an alias of it) marks the function
        // async. Unwrap it and continue with `T` as the effective return type — matching how a
        // real `async fn` presents its `Output` to the rest of the pipeline. Other shapes, like
        // `Pin<T>` or `Box<dyn Future<…>>` on their own, are left as-is and rejected below.
        let resolved = self.resolve_type(ir, cache, syn_ty)?;
        let (resolved, is_async) = match resolved.pinned_boxed_future_output() {
            Some(output) => (output.clone(), true),
            None => (resolved, false),
        };
        Ok(match resolved {
            Type::Unit => ReturnType {
                ok: None,
                err: None,
                is_async,
            },
            Type::Result(ok, err) => {
                let ok = match *ok {
                    Type::Unit => None,
                    ty => Some(ty.try_into_uniffi_meta(self.file_id(), syn_ty.span(), self_ty)?),
                };
                let err = err.try_into_uniffi_meta(self.file_id(), syn_ty.span(), self_ty)?;
                ReturnType {
                    ok,
                    err: Some(err),
                    is_async,
                }
            }
            Type::Ref { .. } => {
                return Err(Error::new(self.file_id(), syn_ty.span(), InvalidReturnType));
            }
            ty => ReturnType {
                ok: Some(ty.try_into_uniffi_meta(self.file_id(), syn_ty.span(), self_ty)?),
                err: None,
                is_async,
            },
        })
    }

    pub fn resolve_self_type(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        syn_ty: &syn::Type,
    ) -> Result<SelfType> {
        match self.resolve_type(ir, cache, syn_ty)? {
            Type::Ref { mutable: false, ty } if ty.is_self() => Ok(SelfType {
                takes_self_by_arc: false,
            }),
            Type::Arc(ty) if ty.is_self() => Ok(SelfType {
                takes_self_by_arc: true,
            }),
            // Records and enums can also take `self` by value, since they're lifted by value
            ty if ty.is_self() => Ok(SelfType {
                takes_self_by_arc: false,
            }),
            _ => Err(Error::new(self.file_id(), syn_ty.span(), InvalidSelfType)),
        }
    }

    /// Resolve the path of a type
    ///
    /// Paths to the original item of a remote type resolve to the remote type.
    /// See [crate::remote_types::resolve_remote_items].
    fn resolve_type_path(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        path: &syn::Path,
        context: &ResolveTypeContext,
    ) -> Result<Self> {
        let result = self.resolve(ir, cache, path, Namespace::Type);
        let original_path = match &result {
            Ok(resolved) if matches!(resolved.item()?, Item::NonUniffi(_, _)) => {
                resolved.path_string()
            }
            Err(e) => match &e.kind {
                NotFound(path) => path.clone(),
                _ => return result,
            },
            _ => return result,
        };
        match ir
            .remote_type_paths
            .get(&(context.crate_name.clone(), original_path))
        {
            Some(remote_path) => self.resolve(ir, cache, remote_path, Namespace::Type),
            None => result,
        }
    }

    fn _resolve_type(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        mut ty: &syn::Type,
        context: &mut ResolveTypeContext,
    ) -> Result<Type> {
        // Unwrap paren/groups
        loop {
            match ty {
                syn::Type::Paren(ty_paren) => {
                    ty = &ty_paren.elem;
                }
                syn::Type::Group(ty_group) => {
                    ty = &ty_group.elem;
                }
                _ => break,
            }
        }

        match ty {
            syn::Type::Reference(ty_ref) => Ok(Type::Ref {
                mutable: ty_ref.mutability.is_some(),
                ty: Box::new(self._resolve_type(ir, cache, &ty_ref.elem, context)?),
            }),
            syn::Type::Tuple(tuple) if tuple.elems.is_empty() => Ok(Type::Unit),
            syn::Type::Slice(ty_slice) => Ok(Type::Slice(Box::new(self._resolve_type(
                ir,
                cache,
                &ty_slice.elem,
                context,
            )?))),
            syn::Type::Path(ty_path) => {
                if ty_path.path.is_ident("Self") {
                    return Ok(Type::SelfTy);
                }
                let path_to_type = self.resolve_type_path(ir, cache, &ty_path.path, context)?;
                // We can use `mem::take` to remove the generic_params and use them for this lookup.
                // If we need to recurse another level, we want a new set of generic params anyways.
                let generics = GenericArgs::new_with_context_params(
                    self.file_id(),
                    &ty_path.path,
                    mem::take(&mut context.generic_params),
                )?;

                match path_to_type.item()? {
                    Item::Record(_) => {
                        generics.check_empty(self.file_id())?;
                        let names = path_to_type.public_path_to_item(ir, cache)?;
                        Ok(Type::Record {
                            module_path: names.module_path,
                            name: names.name,
                        })
                    }
                    Item::Enum(_) => {
                        generics.check_empty(self.file_id())?;
                        let names = path_to_type.public_path_to_item(ir, cache)?;
                        Ok(Type::Enum {
                            module_path: names.module_path,
                            name: names.name,
                        })
                    }
                    Item::Object(_) => {
                        generics.check_empty(self.file_id())?;
                        let names = path_to_type.public_path_to_item(ir, cache)?;
                        Ok(Type::Object {
                            module_path: names.module_path,
                            name: names.name,
                        })
                    }
                    Item::Type(type_alias) => {
                        if !context.paths_seen.insert(path_to_type.path_string()) {
                            return Err(Error::new(self.file_id(), ty.span(), CycleDetected));
                        }
                        let module_path = path_to_type.parent()?;
                        context.generic_params = generics
                            .resolve_generic_params(
                                ir,
                                cache,
                                &module_path,
                                self,
                                &type_alias.generics,
                            )
                            .context(self.file_id(), ty.span(), "while resolving type")?;
                        module_path._resolve_type(ir, cache, &type_alias.ty, context)
                    }
                    Item::Builtin(item) => {
                        if !item.has_generic_args() {
                            generics.check_empty(self.file_id())?;
                        }
                        Ok(match item {
                            BuiltinItem::UnitType => Type::Unit,
                            BuiltinItem::Boolean => Type::Boolean,
                            BuiltinItem::String => Type::String,
                            BuiltinItem::Str => Type::Str,
                            BuiltinItem::UInt8 => Type::UInt8,
                            BuiltinItem::Int8 => Type::Int8,
                            BuiltinItem::UInt16 => Type::UInt16,
                            BuiltinItem::Int16 => Type::Int16,
                            BuiltinItem::UInt32 => Type::UInt32,
                            BuiltinItem::Int32 => Type::Int32,
                            BuiltinItem::UInt64 => Type::UInt64,
                            BuiltinItem::Int64 => Type::Int64,
                            BuiltinItem::Float32 => Type::Float32,
                            BuiltinItem::Float64 => Type::Float64,
                            BuiltinItem::SystemTime => Type::SystemTime,
                            BuiltinItem::Duration => Type::Duration,
                            BuiltinItem::UnexpectedUniFFICallbackError => {
                                Type::UnexpectedUniFFICallbackError
                            }
                            BuiltinItem::Option => {
                                let inner = generics.resolve1(ir, cache, self)?;
                                Type::Option(Box::new(inner))
                            }
                            BuiltinItem::Vec => {
                                let inner = generics.resolve1(ir, cache, self)?;
                                Type::Vec(Box::new(inner))
                            }
                            BuiltinItem::Arc => {
                                let inner = generics.resolve1(ir, cache, self)?;
                                Type::Arc(Box::new(inner))
                            }
                            BuiltinItem::Box => {
                                let inner = generics.resolve1(ir, cache, self)?;
                                Type::Box(Box::new(inner))
                            }
                            BuiltinItem::Pin => {
                                let inner = generics.resolve1(ir, cache, self)?;
                                Type::Pin(Box::new(inner))
                            }
                            BuiltinItem::HashMap => {
                                let (key, value) = generics.resolve2(ir, cache, self)?;
                                Type::HashMap(Box::new(key), Box::new(value))
                            }
                            BuiltinItem::HashSet => {
                                let key = generics.resolve1(ir, cache, self)?;
                                Type::HashSet(Box::new(key))
                            }
                            BuiltinItem::Result => {
                                let (ok, err) = generics.resolve2(ir, cache, self)?;
                                Type::Result(Box::new(ok), Box::new(err))
                            }
                            _ => return Err(Error::new(self.file_id(), ty.span(), InvalidType)),
                        })
                    }
                    Item::Trait { .. } => {
                        Err(Error::new(self.file_id(), ty.span(), TraitWithoutDyn))
                    }
                    Item::CustomType(custom_type) => {
                        let module_path = path_to_type.parent()?;
                        let bridge_type_module_path = path_to_type.crate_root()?.resolve(
                            ir,
                            cache,
                            &custom_type.macro_call_module_path,
                            Namespace::Type,
                        )?;
                        let bridge_type = Box::new(bridge_type_module_path.resolve_type(
                            ir,
                            cache,
                            &custom_type.macro_call.bridge_type,
                        )?);

                        Ok(Type::Custom {
                            module_path: module_path.path_string(),
                            name: custom_type.macro_call.ident.unraw().to_string(),
                            bridge_type,
                        })
                    }
                    Item::Udl(ty) => Ok(Type::Udl(ty.clone())),
                    Item::NonUniffi(_vis, ident) => Ok(Type::NonUniffi {
                        module_id: path_to_type.module()?.id,
                        ident: ident.clone(),
                    }),
                    _ => Err(Error::new(self.file_id(), ty.span(), InvalidType)),
                }
            }
            syn::Type::TraitObject(ty_trait) => {
                let trait_bounds = ty_trait
                    .bounds
                    .iter()
                    .filter_map(|param_bound| match param_bound {
                        TypeParamBound::Trait(trait_bound) => Some(&trait_bound.path),
                        _ => None,
                    })
                    .collect::<Vec<_>>();

                // A `dyn Future<Output = T>` (with any number of extra bounds such as
                // `+ Send + Sync`) is an async return type. Look for a bound that resolves to
                // the `Future` builtin — resolving through the builtin means aliases and
                // renamed imports of `Future` are handled — then use its `Output` associated
                // type as the value the future produces.
                for bound_path in &trait_bounds {
                    let Ok(resolved) = self.resolve(ir, cache, bound_path, Namespace::Type) else {
                        continue;
                    };
                    if matches!(resolved.item(), Ok(Item::Builtin(BuiltinItem::Future))) {
                        let output = future_output_arg(self.file_id(), bound_path)?;
                        let output = self.resolve_type(ir, cache, output)?;
                        return Ok(Type::Future(Box::new(output)));
                    }
                }

                if trait_bounds.len() != 1 {
                    return Err(Error::new(self.file_id(), ty.span(), InvalidDynTrait));
                }
                let trait_path = self.resolve(ir, cache, trait_bounds[0], Namespace::Type)?;
                match trait_path.item()? {
                    Item::Trait(tr) => {
                        // Use the trait's own public path, not the referencing module's —
                        // the reference must match the metadata generated for the trait's
                        // definition, which may live in another module or crate.
                        let names = trait_path.public_path_to_item(ir, cache)?;
                        Ok(Type::Trait {
                            module_path: names.module_path,
                            name: names.name,
                            export_ty: tr.attrs.export_ty,
                        })
                    }
                    Item::Udl(uniffi_meta::Type::Object {
                        module_path,
                        name,
                        imp: ObjectImpl::Trait(TraitKind::RustOnly),
                    }) => Ok(Type::Trait {
                        module_path: module_path.clone(),
                        name: name.clone(),
                        export_ty: TraitExportType::TraitInterface(TraitKind::RustOnly),
                    }),
                    Item::Udl(uniffi_meta::Type::Object {
                        module_path,
                        name,
                        imp: ObjectImpl::Trait(TraitKind::ForeignOnly),
                    }) => Ok(Type::Trait {
                        module_path: module_path.clone(),
                        name: name.clone(),
                        export_ty: TraitExportType::TraitInterface(TraitKind::ForeignOnly),
                    }),
                    Item::Udl(uniffi_meta::Type::Object {
                        module_path,
                        name,
                        imp: ObjectImpl::Trait(TraitKind::Both),
                    }) => Ok(Type::Trait {
                        module_path: module_path.clone(),
                        name: name.clone(),
                        export_ty: TraitExportType::TraitInterface(TraitKind::Both),
                    }),
                    Item::Udl(uniffi_meta::Type::CallbackInterface { module_path, name }) => {
                        Ok(Type::Trait {
                            module_path: module_path.clone(),
                            name: name.clone(),
                            export_ty: TraitExportType::CallbackInterface,
                        })
                    }
                    _ => Err(Error::new(self.file_id(), ty.span(), ExpectedTrait)),
                }
            }
            _ => Err(Error::new(self.file_id(), ty.span(), InvalidType)),
        }
    }
}

/// Context for `resolve_type` this tracks data needed for recursive calls via type aliases
#[derive(Default)]
struct ResolveTypeContext {
    /// Crate that the type is resolved for.
    ///
    /// Used to look up remote types, each crate has its own.
    crate_name: String,
    /// Paths that we've seen while resolving a type.
    ///
    /// Used to detect cycles between type aliases
    paths_seen: HashSet<String>,
    /// Context for looking up generic arguments
    ///
    /// This stores the generic parameters from the previous type aliases.
    /// For example, `T`, `E` from `type ResultAlias<T, E=Error> = Result<T, E>`
    generic_params: HashMap<Ident, Type>,
}

impl ResolveTypeContext {
    fn new(path: &RPath<'_>) -> Result<Self> {
        Ok(Self {
            crate_name: path.crate_name()?,
            ..Self::default()
        })
    }
}

pub struct GenericArgs<'a> {
    args: Option<&'a AngleBracketedGenericArguments>,
    generic_params: HashMap<Ident, Type>,
}

impl<'a> GenericArgs<'a> {
    pub fn new(source: FileId, path: &'a Path) -> Result<Self> {
        Self::new_with_context_params(source, path, HashMap::default())
    }

    fn new_with_context_params(
        source: FileId,
        path: &'a Path,
        generic_params: HashMap<Ident, Type>,
    ) -> Result<Self> {
        for seg in path.segments.iter().take(path.segments.len() - 1) {
            if !seg.arguments.is_empty() {
                return Err(Error::new(source, seg.span(), InvalidGenericArg));
            }
        }
        let last_segment = &path.segments.last().unwrap();
        match &last_segment.arguments {
            PathArguments::Parenthesized(_) => {
                Err(Error::new(source, last_segment.span(), InvalidGenericArg))
            }
            PathArguments::AngleBracketed(args) if !args.args.is_empty() => Ok(Self {
                args: Some(args),
                generic_params,
            }),
            _ => Ok(Self {
                args: None,
                generic_params,
            }),
        }
    }

    pub fn check_empty(&self, source: FileId) -> Result<()> {
        match &self.args {
            Some(_) => Err(Error::new(source, self.args.span(), InvalidGenericArg)),
            None => Ok(()),
        }
    }

    pub fn resolve1<'ir>(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        path: &RPath<'ir>,
    ) -> Result<Type> {
        let args = self.get_args_and_check_len(path.file_id(), 1)?;
        self.resolve_arg(ir, cache, path, args[0])
    }

    pub fn resolve2<'ir>(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        path: &RPath<'ir>,
    ) -> Result<(Type, Type)> {
        let args = self.get_args_and_check_len(path.file_id(), 2)?;
        Ok((
            self.resolve_arg(ir, cache, path, args[0])?,
            self.resolve_arg(ir, cache, path, args[1])?,
        ))
    }

    pub fn args(&self) -> Vec<&GenericArgument> {
        match &self.args {
            None => vec![],
            Some(args) => args.args.iter().collect(),
        }
    }

    fn get_args_and_check_len(
        &self,
        source: FileId,
        expected: usize,
    ) -> Result<Vec<&GenericArgument>> {
        let args = self.args();
        if args.len() != expected {
            Err(Error::new(
                source,
                self.args.span(),
                InvalidGenericArgLength { expected },
            ))
        } else {
            Ok(args)
        }
    }

    fn resolve_generic_params<'ir>(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        generic_mod: &RPath<'ir>,
        type_mod: &RPath<'ir>,
        generics: &Generics,
    ) -> Result<HashMap<Ident, Type>> {
        let type_params = generics
            .params
            .iter()
            .filter_map(|param| match param {
                GenericParam::Type(t) => Some(t),
                GenericParam::Lifetime(_) | GenericParam::Const(_) => None,
            })
            .collect::<Vec<_>>();
        let args = self.args();
        if args.len() > type_params.len() {
            return Err(Error::new(
                generic_mod.file_id(),
                self.args.span(),
                TooManyGenericArgs,
            ));
        }
        let mut resolved = HashMap::new();
        for (i, param) in type_params.iter().enumerate() {
            if i < args.len() {
                resolved.insert(
                    param.ident.clone(),
                    self.resolve_arg(ir, cache, type_mod, args[i])?,
                );
            } else if let Some(default_ty) = &param.default {
                resolved.insert(
                    param.ident.clone(),
                    generic_mod._resolve_type(
                        ir,
                        cache,
                        default_ty,
                        &mut ResolveTypeContext::new(generic_mod)?,
                    )?,
                );
            } else {
                return Err(Error::new(
                    generic_mod.file_id(),
                    self.args.span(),
                    MissingGenericArg,
                ));
            }
        }
        Ok(resolved)
    }

    fn resolve_arg<'ir>(
        &self,
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        path: &RPath<'ir>,
        arg: &GenericArgument,
    ) -> Result<Type> {
        match arg {
            GenericArgument::Type(ty) => {
                // Check if the type matches an identifier in the type_context (i.e. it matches a
                // generic param the type alias that we're resolving).
                match ty {
                    syn::Type::Path(ty_path)
                        if ty_path.path.leading_colon.is_none()
                            && ty_path.path.segments.len() == 1 =>
                    {
                        if let Some(resolved_type) = ty_path
                            .path
                            .get_ident()
                            .and_then(|i| self.generic_params.get(i))
                        {
                            return Ok(resolved_type.clone());
                        }
                    }
                    _ => (),
                }
                path.resolve_type(ir, cache, ty)
            }
            _ => Err(Error::new(
                path.file_id(),
                self.args.span(),
                MissingGenericArg,
            )),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{paths::tests::path_for_module, CompileEnv, ErrorKind};
    use uniffi_meta::{ObjectImpl, TraitKind};

    fn run_resolve_type<'ir>(
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        module_path: &str,
        ty: &str,
    ) -> Result<Type, ErrorKind> {
        let module = path_for_module(ir, module_path);
        module
            .resolve_type(ir, cache, &syn::parse_str(ty).unwrap())
            .map_err(|e| e.kind)
    }

    fn run_resolve_uniffi_meta_type<'ir>(
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        module_path: &str,
        ty: &str,
        self_ty: Option<&uniffi_meta::Type>,
    ) -> Result<uniffi_meta::Type, ErrorKind> {
        let module = path_for_module(ir, module_path);
        module
            .resolve_uniffi_meta_type(ir, cache, &syn::parse_str(ty).unwrap(), self_ty)
            .map_err(|e| e.kind)
    }

    fn run_resolve_return_type<'ir>(
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        module_path: &str,
        ty: &str,
        self_ty: Option<&uniffi_meta::Type>,
    ) -> Result<ReturnType, ErrorKind> {
        let module = path_for_module(ir, module_path);
        module
            .resolve_return_type(ir, cache, &syn::parse_str(ty).unwrap(), self_ty)
            .map_err(|e| e.kind)
    }

    fn run_resolve_arg<'ir>(
        ir: &'ir Ir,
        cache: &mut LookupCache<'ir>,
        module_path: &str,
        ty: &str,
        self_ty: Option<&uniffi_meta::Type>,
    ) -> Result<ArgType, ErrorKind> {
        let module = path_for_module(ir, module_path);
        module
            .resolve_arg(ir, cache, &syn::parse_str(ty).unwrap(), self_ty)
            .map_err(|e| e.kind)
    }

    #[test]
    fn test_resolve_builtin_types() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "()"),
            Ok(Type::Unit)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "String"),
            Ok(Type::String)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "bool"),
            Ok(Type::Boolean)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "i8"),
            Ok(Type::Int8)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "std::primitive::u8"),
            Ok(Type::UInt8)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "::std::primitive::i16"),
            Ok(Type::Int16)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "::core::primitive::u16"),
            Ok(Type::UInt16)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "i32"),
            Ok(Type::Int32)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "u32"),
            Ok(Type::UInt32)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "i64"),
            Ok(Type::Int64)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "u64"),
            Ok(Type::UInt64)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "f32"),
            Ok(Type::Float32)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "f64"),
            Ok(Type::Float64)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "f64"),
            Ok(Type::Float64)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "std::time::SystemTime"),
            Ok(Type::SystemTime)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "std::time::Duration"),
            Ok(Type::Duration)
        );
        // Builtin type using an alias
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "RenamedU64"),
            Ok(Type::UInt64)
        );
        // Generics are invalid for simple types
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "String<u32>"),
            Err(ErrorKind::InvalidGenericArg)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "String<>"),
            Ok(Type::String)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "std::primitive::unit"),
            Ok(Type::Unit)
        );
    }

    #[test]
    fn test_resolve_user_types() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "String"),
            Ok(Type::String)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "std::primitive::u32"),
            Ok(Type::UInt32)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "Mod1Record"),
            Ok(Type::Record {
                module_path: "types::mod1".into(),
                name: "Mod1Record".into(),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "TestEnum"),
            Ok(Type::Enum {
                module_path: "types".into(),
                name: "TestEnum".into(),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "TestEnum"),
            Ok(Type::Enum {
                module_path: "types".into(),
                name: "TestEnum".into(),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "TestError"),
            Ok(Type::Enum {
                module_path: "types".into(),
                name: "TestError".into(),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "TestInterface"),
            Ok(Type::Object {
                module_path: "types".into(),
                name: "TestInterface".into(),
            })
        );
        // Generics are invalid for user types
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "TestRecord<String>"),
            Err(ErrorKind::InvalidGenericArg)
        );
    }

    #[test]
    fn test_resolve_custom_types() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "JsonObject"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "JsonObject".into(),
                bridge_type: Box::new(Type::String),
            })
        );
        // Builtin is a user type and also that type is not reachable from the
        // module where the custom type is used.
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "super::CustomRecord"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "CustomRecord".into(),
                bridge_type: Box::new(Type::Record {
                    module_path: "types".into(),
                    name: "TestRecord".into(),
                }),
            })
        );

        // Test a custom_newtype
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "Guid"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "Guid".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );

        // Test complex imports.  Here the `uniffi::custom_type` macro has been imported through
        // multiple use statements and also renamed.
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "Handle"),
            Ok(Type::Custom {
                module_path: "types::mod1".into(),
                name: "Handle".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );
    }

    #[test]
    fn test_custom_types_in_different_modules() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        // Test referencing CustomRecord from the module with the `custom_type!` macro
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "CustomRecord2"),
            Ok(Type::Custom {
                // When the `custom_type!` macro is called from a different module than the Rust
                // type, what should the module path be?
                //
                // For now, we use the module path of the Rust type, maybe we should use the other
                // one.
                module_path: "types".into(),
                name: "CustomRecord2".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );
        // Test referencing CustomRecord from it's source module
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "CustomRecord2"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "CustomRecord2".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );
        // Test an import from a third module
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod2", "CustomRecord2"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "CustomRecord2".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );

        // Test a bridge type defined in one module and the custom type in a different module
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "CustomRecord3"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "CustomRecord3".into(),
                bridge_type: Box::new(Type::Record {
                    module_path: "types::mod1".into(),
                    name: "CustomRecord3BridgeType".into(),
                }),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "CustomRecord3"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "CustomRecord3".into(),
                bridge_type: Box::new(Type::Record {
                    module_path: "types::mod1".into(),
                    name: "CustomRecord3BridgeType".into(),
                }),
            })
        );
    }

    #[test]
    fn test_custom_types_with_type_aliases() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "CustomRecord4Alias"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "CustomRecord4Alias".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "CustomRecord4"),
            Ok(Type::Custom {
                module_path: "types".into(),
                // The custom type name is always the alias name
                name: "CustomRecord4Alias".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );
        // Test an import from a third module
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod2", "CustomRecord4AliasAlias"),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "CustomRecord4Alias".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );
    }

    #[test]
    fn test_resolve_compound_types() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "Vec<String>"),
            Ok(Type::Vec(Box::new(Type::String)))
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "types",
                "std::collections::HashMap<u32, TestRecord>"
            ),
            Ok(Type::HashMap(
                Box::new(Type::UInt32),
                Box::new(Type::Record {
                    module_path: "types".into(),
                    name: "TestRecord".into(),
                })
            ))
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "std::collections::HashSet<u32>"),
            Ok(Type::HashSet(Box::new(Type::UInt32)))
        );
        // Resolution edge case, the generic type is in a different module than its arguments
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "types::mod1",
                "super::HashMap<u32, Mod1Record>"
            ),
            Ok(Type::HashMap(
                Box::new(Type::UInt32),
                Box::new(Type::Record {
                    module_path: "types::mod1".into(),
                    name: "Mod1Record".into(),
                })
            ))
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "Option::<mod1::Mod1Record>"),
            Ok(Type::Option(Box::new(Type::Record {
                module_path: "types::mod1".into(),
                name: "Mod1Record".into(),
            })))
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "std::sync::Arc<u8>"),
            Ok(Type::Arc(Box::new(Type::UInt8))),
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "Box<String>"),
            Ok(Type::Box(Box::new(Type::String))),
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "types",
                "std::sync::Arc<std::sync::Arc<Box<String>>>"
            ),
            Ok(Type::Arc(Box::new(Type::Arc(Box::new(Type::Box(
                Box::new(Type::String)
            )))))),
        );

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "Result<u8, TestError>"),
            Ok(Type::Result(
                Box::new(Type::UInt8),
                Box::new(Type::Enum {
                    module_path: "types".into(),
                    name: "TestError".into(),
                }),
            ))
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "Result<(), TestError>"),
            Ok(Type::Result(
                Box::new(Type::Unit),
                Box::new(Type::Enum {
                    module_path: "types".into(),
                    name: "TestError".into(),
                }),
            ))
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "types",
                "::std::result::Result<(), TestError>"
            ),
            Ok(Type::Result(
                Box::new(Type::Unit),
                Box::new(Type::Enum {
                    module_path: "types".into(),
                    name: "TestError".into(),
                }),
            ))
        );
    }

    #[test]
    fn test_resolve_type_trait_objects() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "dyn TraitInterface"),
            Ok(Type::Trait {
                module_path: "types::mod1".into(),
                name: "TraitInterface".into(),
                export_ty: TraitExportType::TraitInterface(TraitKind::RustOnly),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "dyn mod1::TraitInterface"),
            Ok(Type::Trait {
                module_path: "types::mod1".into(),
                name: "TraitInterface".into(),
                export_ty: TraitExportType::TraitInterface(TraitKind::RustOnly),
            })
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "types::mod1",
                "dyn TraitInterfaceWithForeign"
            ),
            Ok(Type::Trait {
                module_path: "types::mod1".into(),
                name: "TraitInterfaceWithForeign".into(),
                export_ty: TraitExportType::TraitInterface(TraitKind::Both),
            })
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "types::mod1",
                "dyn TraitInterfaceForeignOnly"
            ),
            Ok(Type::Trait {
                module_path: "types::mod1".into(),
                name: "TraitInterfaceForeignOnly".into(),
                export_ty: TraitExportType::TraitInterface(TraitKind::ForeignOnly),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "dyn CallbackInterface"),
            Ok(Type::Trait {
                module_path: "types::mod1".into(),
                name: "CallbackInterface".into(),
                export_ty: TraitExportType::CallbackInterface,
            })
        );

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "TraitInterface"),
            Err(ErrorKind::TraitWithoutDyn)
        );

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "dyn MyTrait + Send"),
            Err(ErrorKind::InvalidDynTrait)
        );

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "dyn MyRecord"),
            Err(ErrorKind::NotFound("MyRecord".into()))
        );
    }

    #[test]
    fn test_resolve_type_with_type_aliases() {
        let ir = Ir::new_for_test(&["type_aliases"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "RecordAlias"),
            Ok(Type::Record {
                module_path: "type_aliases".into(),
                name: "Record".into(),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "SubmoduleRecordAlias"),
            Ok(Type::Record {
                module_path: "type_aliases::submod".into(),
                name: "Record2".into(),
            })
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "type_aliases::submod2",
                "SubmoduleRecordAlias"
            ),
            Ok(Type::Record {
                module_path: "type_aliases::submod".into(),
                name: "Record2".into(),
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "UnitAlias"),
            Ok(Type::Unit)
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "FileResult<Record>"),
            Ok(Type::Result(
                Box::new(Type::Record {
                    module_path: "type_aliases".into(),
                    name: "Record".into(),
                }),
                Box::new(Type::Enum {
                    module_path: "type_aliases".into(),
                    name: "FileError".into(),
                })
            ))
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "FileResult2<()>"),
            Ok(Type::Result(
                Box::new(Type::Unit),
                Box::new(Type::Enum {
                    module_path: "type_aliases".into(),
                    name: "FileError".into(),
                })
            ))
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "type_aliases",
                "FileResult2<Record, OtherError>"
            ),
            Ok(Type::Result(
                Box::new(Type::Record {
                    module_path: "type_aliases".into(),
                    name: "Record".into(),
                }),
                Box::new(Type::Enum {
                    module_path: "type_aliases".into(),
                    name: "OtherError".into(),
                }),
            ))
        );
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "type_aliases::submod",
                "super::FileResult2<Record2>"
            ),
            Ok(Type::Result(
                Box::new(Type::Record {
                    module_path: "type_aliases::submod".into(),
                    name: "Record2".into(),
                }),
                Box::new(Type::Enum {
                    module_path: "type_aliases".into(),
                    name: "FileError".into(),
                }),
            ))
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "&Self"),
            Ok(Type::Ref {
                mutable: false,
                ty: Box::new(Type::SelfTy)
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "&mut Self"),
            Ok(Type::Ref {
                mutable: true,
                ty: Box::new(Type::SelfTy)
            })
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "::std::sync::Arc<Self>"),
            Ok(Type::Arc(Box::new(Type::SelfTy)))
        );
        // This should fail because `RecordAlias` is in not defined in `type_aliases::submod`, even
        // though it is defined in the module that `FileResult2` lives in
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "type_aliases::submod",
                "super::FileResult2<RecordAlias>"
            ),
            Err(ErrorKind::NotFound("RecordAlias".into())),
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "FileResult3"),
            Ok(Type::Result(
                Box::new(Type::UInt32),
                Box::new(Type::Enum {
                    module_path: "type_aliases".into(),
                    name: "FileError".into(),
                }),
            ))
        );

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "CircularAlias"),
            Err(ErrorKind::CycleDetected),
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "type_aliases", "FileResult<FileResult>"),
            Err(ErrorKind::MissingGenericArg),
        );
    }

    #[test]
    fn test_resolve_box_types() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        // Right now we just ignore the box since it doesn't make a difference in the generated
        // bindings.  If we want to use this to generate scaffolding, then we'll need something
        // like a uniffi_meta::Box variant.

        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "types::mod1", "Box<u32>", None),
            Ok(uniffi_meta::Type::Box {
                inner_type: Box::new(uniffi_meta::Type::UInt32),
            })
        );

        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "types", "Box<TestRecord>", None),
            Ok(uniffi_meta::Type::Box {
                inner_type: Box::new(uniffi_meta::Type::Record {
                    module_path: "types".into(),
                    name: "TestRecord".into(),
                })
            })
        );
    }

    #[test]
    fn test_resolve_type_references() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types::mod1", "&std::primitive::u32"),
            Ok(Type::Ref {
                mutable: false,
                ty: Box::new(Type::UInt32),
            })
        );

        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "&Result<TestRecord, TestError>"),
            Ok(Type::Ref {
                mutable: false,
                ty: Box::new(Type::Result(
                    Box::new(Type::Record {
                        module_path: "types".into(),
                        name: "TestRecord".into(),
                    }),
                    Box::new(Type::Enum {
                        module_path: "types".into(),
                        name: "TestError".into(),
                    }),
                ))
            })
        );
    }

    #[test]
    fn test_remote_types() {
        let ir = Ir::new_for_test(&["remote_types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types", "AnyhowError", None),
            Ok(uniffi_meta::Type::Object {
                module_path: "remote_types".into(),
                name: "AnyhowError".into(),
                imp: ObjectImpl::Struct,
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types", "LogLevel", None),
            Ok(uniffi_meta::Type::Enum {
                module_path: "remote_types".into(),
                name: "LogLevel".into(),
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types::consumer", "Url", None),
            Ok(uniffi_meta::Type::Object {
                module_path: "remote_types::remote".into(),
                name: "Url".into(),
                imp: ObjectImpl::Struct,
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "url::parser::Url",
                None
            ),
            Err(ErrorKind::NotFound("url::parser::Url".into()))
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "anyhow::Error",
                None
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "remote_types".into(),
                name: "AnyhowError".into(),
                imp: ObjectImpl::Struct,
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types::consumer", "usize", None),
            Ok(uniffi_meta::Type::Custom {
                module_path: "remote_types::remote".into(),
                name: "Count".into(),
                builtin: Box::new(uniffi_meta::Type::UInt64),
            })
        );
        for ty in ["serde_json::Value", "json::Value"] {
            assert_eq!(
                run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types::consumer", ty, None),
                Ok(uniffi_meta::Type::Custom {
                    module_path: "remote_types::remote".into(),
                    name: "Json".into(),
                    builtin: Box::new(uniffi_meta::Type::String),
                }),
                "{ty}"
            );
        }
    }

    #[test]
    fn test_remote_types_from_parsed_crates() {
        let ir = Ir::new_for_test_with_remote_crates(
            &["remote_types", "remote_types2"],
            &["remote_lib", "remote_lib2"],
        );
        let mut cache = LookupCache::default();
        let host = uniffi_meta::Type::Object {
            module_path: "remote_types::parsed".into(),
            name: "Host".into(),
            imp: ObjectImpl::Struct,
        };
        let config = uniffi_meta::Type::Record {
            module_path: "remote_types::parsed".into(),
            name: "Config".into(),
        };

        for ty in [
            "remote_lib::Host",
            // The module that defines the item
            "remote_lib::host::Host",
            // Type alias in the other crate
            "remote_lib::HostAlias",
        ] {
            assert_eq!(
                run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types::consumer", ty, None),
                Ok(host.clone()),
                "{ty}"
            );
        }
        // A different item with the same name
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "remote_lib::other::Host",
                None
            ),
            Err(ErrorKind::InvalidType)
        );
        // `remote_lib` re-exports this one from `remote_lib2`
        for ty in ["remote_lib::Config", "remote_lib2::Config"] {
            assert_eq!(
                run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types::consumer", ty, None),
                Ok(config.clone()),
                "{ty}"
            );
        }
        // Remote custom type that was declared with a type alias
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "remote_lib::PortNumber",
                None
            ),
            Ok(uniffi_meta::Type::Custom {
                module_path: "remote_types::parsed".into(),
                name: "Port".into(),
                builtin: Box::new(uniffi_meta::Type::UInt16),
            })
        );
        // `remote_types2` uses the remote type from `remote_types`
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "remote_types2::consumer", "Host", None),
            Ok(host.clone())
        );
        // Both crates declared a remote type for `remote_lib::Shared`, each one uses its own
        for (crate_name, module) in [
            ("remote_types", "remote_types::parsed"),
            ("remote_types2", "remote_types2::shared"),
        ] {
            assert_eq!(
                run_resolve_uniffi_meta_type(
                    &ir,
                    &mut cache,
                    &format!("{crate_name}::consumer"),
                    "remote_lib::Shared",
                    None
                ),
                Ok(uniffi_meta::Type::Object {
                    module_path: module.into(),
                    name: "Shared".into(),
                    imp: ObjectImpl::Struct,
                }),
                "{crate_name}"
            );
        }
        // `remote_types2` didn't declare a remote type for this one
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types2::consumer",
                "remote_lib::Config",
                None
            ),
            Err(ErrorKind::InvalidType)
        );
        // The parser can't find this item in `remote_lib`,
        // so it also needs the path from the declaration
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "remote_lib::Gated",
                None
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "remote_types::parsed".into(),
                name: "Gated".into(),
                imp: ObjectImpl::Struct,
            })
        );
        // The same goes for an item in a module that the parser can't find
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "remote_lib::gated::GatedInModule",
                None
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "remote_types::parsed".into(),
                name: "GatedInModule".into(),
                imp: ObjectImpl::Struct,
            })
        );
        // A different item in that module
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "remote_lib::gated::GatedOther",
                None
            ),
            Err(ErrorKind::NotFound("remote_lib::gated::GatedOther".into()))
        );
        // We didn't parse `anyhow`, so this one still needs the path from the declaration
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "remote_types::consumer",
                "anyhow::Error",
                None
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "remote_types".into(),
                name: "AnyhowError".into(),
                imp: ObjectImpl::Struct,
            })
        );

        // We only parse `remote_lib` and `remote_lib2` to resolve paths
        let mut crate_names = Vec::from_iter(ir.into_metadata_group_map().unwrap().into_keys());
        crate_names.sort();
        assert_eq!(crate_names, ["remote_types", "remote_types2"]);
    }

    #[test]
    fn test_udl_types() {
        let mut ir = Ir::new_for_test(&["udl_types", "udl_types_crate2"]);
        let mut cache = LookupCache::default();
        ir.lookup_root_module_mut("udl_types")
            .unwrap()
            .add_udl_metadata(vec![
                uniffi_meta::RecordMetadata {
                    module_path: "udl_types".into(),
                    name: "UdlRecord".into(),
                    orig_name: None,
                    remote: false,
                    fields: vec![],
                    docstring: None,
                }
                .into(),
                uniffi_meta::ObjectMetadata {
                    module_path: "udl_types".into(),
                    name: "UdlObject".into(),
                    orig_name: None,
                    remote: false,
                    docstring: None,
                    imp: uniffi_meta::ObjectImpl::Struct,
                }
                .into(),
                uniffi_meta::ObjectMetadata {
                    module_path: "udl_types".into(),
                    name: "UdlTrait".into(),
                    orig_name: None,
                    remote: false,
                    docstring: None,
                    imp: uniffi_meta::ObjectImpl::Trait(TraitKind::RustOnly),
                }
                .into(),
                uniffi_meta::CallbackInterfaceMetadata {
                    module_path: "udl_types".into(),
                    name: "UdlCallback".into(),
                    docstring: None,
                }
                .into(),
            ]);

        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "udl_types::mod1", "UdlRecord", None),
            Ok(uniffi_meta::Type::Record {
                module_path: "udl_types".into(),
                name: "UdlRecord".into(),
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "udl_types::mod1",
                "std::sync::Arc<dyn crate::UdlTrait>",
                None,
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "udl_types".into(),
                name: "UdlTrait".into(),
                imp: uniffi_meta::ObjectImpl::Trait(TraitKind::RustOnly),
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "udl_types",
                "Box<dyn UdlCallback>",
                None,
            ),
            Ok(uniffi_meta::Type::CallbackInterface {
                module_path: "udl_types".into(),
                name: "UdlCallback".into(),
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "udl_types_crate2", "UdlRecord", None),
            Ok(uniffi_meta::Type::Record {
                module_path: "udl_types".into(),
                name: "UdlRecord".into(),
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "udl_types", "UdlObject", None),
            Ok(uniffi_meta::Type::Object {
                module_path: "udl_types".into(),
                name: "UdlObject".into(),
                imp: ObjectImpl::Struct,
            })
        );
        assert_eq!(
            run_resolve_return_type(&ir, &mut cache, "udl_types", "Result<(), UdlRecord>", None),
            Ok(ReturnType {
                ok: None,
                err: Some(uniffi_meta::Type::Record {
                    module_path: "udl_types".into(),
                    name: "UdlRecord".into(),
                }),
                is_async: false,
            })
        );
        assert_eq!(
            run_resolve_return_type(
                &ir,
                &mut cache,
                "udl_types",
                "Result<(), std::sync::Arc<UdlObject>>",
                None
            ),
            Ok(ReturnType {
                ok: None,
                err: Some(uniffi_meta::Type::Object {
                    module_path: "udl_types".into(),
                    name: "UdlObject".into(),
                    imp: ObjectImpl::Struct,
                }),
                is_async: false,
            })
        );
        assert_eq!(
            run_resolve_return_type(
                &ir,
                &mut cache,
                "udl_types",
                "Result<(), std::sync::Arc<UdlTrait>>",
                None
            ),
            Ok(ReturnType {
                ok: None,
                err: Some(uniffi_meta::Type::Object {
                    module_path: "udl_types".into(),
                    name: "UdlTrait".into(),
                    imp: ObjectImpl::Trait(TraitKind::RustOnly),
                }),
                is_async: false,
            })
        );
        assert_eq!(
            run_resolve_return_type(
                &ir,
                &mut cache,
                "udl_types",
                "Result<(), Box<UdlCallback>>",
                None
            ),
            Ok(ReturnType {
                ok: None,
                err: Some(uniffi_meta::Type::CallbackInterface {
                    module_path: "udl_types".into(),
                    name: "UdlCallback".into(),
                }),
                is_async: false,
            })
        );
    }

    // Custom types in UDL requires special handling because the presence of the UDL item
    // interferes with finding the actual type.
    #[test]
    fn test_udl_custom_types() {
        // Construct the Ir manually so we can run through the worst-case scenario: the UDL items
        // are present before we resolve items
        let env = CompileEnv::new_for_test();
        let mut ir = Ir::default();
        ir.add_crate_root(
            "types",
            &camino::Utf8PathBuf::from("src/test_src/types.rs"),
            env.clone(),
        )
        .unwrap();
        ir.lookup_root_module_mut("types")
            .unwrap()
            .add_udl_metadata(vec![uniffi_meta::CustomTypeMetadata {
                module_path: "types".into(),
                name: "Guid".into(),
                orig_name: None,
                builtin: uniffi_meta::Type::UInt64,
                docstring: None,
            }
            .into()]);
        ir.resolve_items().expect("resolve_items failed");

        let mut cache = LookupCache::default();
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "Guid",),
            Ok(Type::Custom {
                module_path: "types".into(),
                name: "Guid".into(),
                bridge_type: Box::new(Type::UInt64),
            })
        );
    }

    #[test]
    fn test_result_uniffi_meta() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "types", "TestRecord", None),
            Ok(uniffi_meta::Type::Record {
                module_path: "types".into(),
                name: "TestRecord".into(),
            }),
        );

        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "types",
                "std::sync::Arc<TestInterface>",
                None
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "types".into(),
                name: "TestInterface".into(),
                imp: ObjectImpl::Struct,
            }),
        );

        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "types",
                "::std::sync::Arc<dyn mod1::TraitInterface>",
                None
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "types::mod1".into(),
                name: "TraitInterface".into(),
                imp: ObjectImpl::Trait(TraitKind::RustOnly),
            }),
        );

        let self_ty = uniffi_meta::Type::Object {
            module_path: "types".into(),
            name: "TraitInterface".into(),
            imp: ObjectImpl::Trait(TraitKind::RustOnly),
        };
        assert_eq!(
            run_resolve_uniffi_meta_type(
                &ir,
                &mut cache,
                "types",
                "std::sync::Arc<Self>",
                Some(&self_ty)
            ),
            Ok(uniffi_meta::Type::Object {
                module_path: "types".into(),
                name: "TraitInterface".into(),
                imp: ObjectImpl::Trait(TraitKind::RustOnly),
            }),
        );
    }

    #[test]
    fn test_result_arg() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_arg(&ir, &mut cache, "types", "TestRecord", None),
            Ok(ArgType {
                ty: uniffi_meta::Type::Record {
                    module_path: "types".into(),
                    name: "TestRecord".into(),
                },
                pass_by: uniffi_meta::PassBy::Value,
            }),
        );
        assert_eq!(
            run_resolve_arg(&ir, &mut cache, "types", "&TestRecord", None),
            Ok(ArgType {
                ty: uniffi_meta::Type::Record {
                    module_path: "types".into(),
                    name: "TestRecord".into(),
                },
                pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
            }),
        );
        assert_eq!(
            run_resolve_arg(
                &ir,
                &mut cache,
                "types",
                "&::std::sync::Arc<TestInterface>",
                None
            ),
            Ok(ArgType {
                ty: uniffi_meta::Type::Object {
                    module_path: "types".into(),
                    name: "TestInterface".into(),
                    imp: ObjectImpl::Struct,
                },
                pass_by: uniffi_meta::PassBy::Ref { is_arc: true },
            }),
        );
        assert_eq!(
            run_resolve_arg(&ir, &mut cache, "types", "&dyn mod1::TraitInterface", None),
            Ok(ArgType {
                ty: uniffi_meta::Type::Object {
                    module_path: "types::mod1".into(),
                    name: "TraitInterface".into(),
                    imp: ObjectImpl::Trait(TraitKind::RustOnly),
                },
                pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
            }),
        );
        assert_eq!(
            run_resolve_arg(&ir, &mut cache, "types", "&[TestRecord]", None),
            Ok(ArgType {
                ty: uniffi_meta::Type::Sequence {
                    inner_type: Box::new(uniffi_meta::Type::Record {
                        module_path: "types".into(),
                        name: "TestRecord".into(),
                    }),
                },
                pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
            }),
        );
        // A `&mut [T]` slice of non-u8 elements is copied by value, so `&mut`
        // carries no mutation intent. pass_by remains as Ref.
        assert_eq!(
            run_resolve_arg(&ir, &mut cache, "types", "&mut [TestRecord]", None),
            Ok(ArgType {
                ty: uniffi_meta::Type::Sequence {
                    inner_type: Box::new(uniffi_meta::Type::Record {
                        module_path: "types".into(),
                        name: "TestRecord".into(),
                    }),
                },
                pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
            }),
        );
        // `&[u8]` is zero-copy bytes, by-ref but not mutable.
        assert_eq!(
            run_resolve_arg(&ir, &mut cache, "types", "&[u8]", None),
            Ok(ArgType {
                ty: uniffi_meta::Type::Bytes,
                pass_by: uniffi_meta::PassBy::Ref { is_arc: false },
            }),
        );
        // `&mut [u8]` is zero-copy mutable bytes.
        assert_eq!(
            run_resolve_arg(&ir, &mut cache, "types", "&mut [u8]", None),
            Ok(ArgType {
                ty: uniffi_meta::Type::Bytes,
                pass_by: uniffi_meta::PassBy::MutRef,
            }),
        );
    }

    #[test]
    fn test_raw_ident() {
        let mut ir = Ir::new_for_test(&["raw_idents"]);
        let mut cache = LookupCache::default();
        ir.lookup_root_module_mut("raw_idents")
            .unwrap()
            .add_udl_metadata(vec![uniffi_meta::RecordMetadata {
                module_path: "raw_idents".into(),
                name: "Record".into(),
                orig_name: None,
                remote: false,
                fields: vec![],
                docstring: None,
            }
            .into()]);

        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "raw_idents", "RecordWrapper", None),
            Ok(uniffi_meta::Type::Custom {
                module_path: "raw_idents".into(),
                name: "RecordWrapper".into(),
                builtin: Box::new(uniffi_meta::Type::Record {
                    module_path: "raw_idents".into(),
                    name: "Record".into(),
                })
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "raw_idents", "RecordWrapper2", None),
            Ok(uniffi_meta::Type::Custom {
                module_path: "raw_idents".into(),
                name: "RecordWrapper2".into(),
                builtin: Box::new(uniffi_meta::Type::Record {
                    module_path: "raw_idents".into(),
                    name: "Record".into(),
                })
            })
        );
        assert_eq!(
            run_resolve_uniffi_meta_type(&ir, &mut cache, "raw_idents", "Guid", None),
            Ok(uniffi_meta::Type::Custom {
                module_path: "raw_idents".into(),
                name: "Guid".into(),
                builtin: Box::new(uniffi_meta::Type::UInt64),
            })
        );
    }

    #[test]
    fn test_resolve_boxed_future_return_type() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        // `Pin<Box<dyn Future<Output = T>>>` is recognized as an async return type, unwrapping
        // to `T`. This is the shape `#[async_trait]` expands `async fn ... -> T` into.
        assert_eq!(
            run_resolve_return_type(
                &ir,
                &mut cache,
                "types",
                "::std::pin::Pin<Box<dyn ::std::future::Future<Output = u8> + Send>>",
                None,
            ),
            Ok(ReturnType {
                ok: Some(uniffi_meta::Type::UInt8),
                err: None,
                is_async: true,
            })
        );

        // `Output = ()` is an async function with no return value.
        assert_eq!(
            run_resolve_return_type(
                &ir,
                &mut cache,
                "types",
                "::std::pin::Pin<Box<dyn ::std::future::Future<Output = ()> + Send + 'static>>",
                None,
            ),
            Ok(ReturnType {
                ok: None,
                err: None,
                is_async: true,
            })
        );

        // The `Output` may itself be a `Result`, giving an async fallible function.
        assert_eq!(
            run_resolve_return_type(
                &ir,
                &mut cache,
                "types",
                "::core::pin::Pin<Box<dyn ::core::future::Future<Output = Result<u8, u8>> + Send>>",
                None,
            ),
            Ok(ReturnType {
                ok: Some(uniffi_meta::Type::UInt8),
                err: Some(uniffi_meta::Type::UInt8),
                is_async: true,
            })
        );

        // A plain return type is not async.
        assert_eq!(
            run_resolve_return_type(&ir, &mut cache, "types", "u8", None),
            Ok(ReturnType {
                ok: Some(uniffi_meta::Type::UInt8),
                err: None,
                is_async: false,
            })
        );

        // Only the exact `Pin<Box<dyn Future<…>>>` shape is async. Other uses of `Pin`, or a
        // boxed future that isn't pinned, aren't supported return types.
        for ty in [
            "::std::pin::Pin<TestRecord>",
            "::std::pin::Pin<Box<TestRecord>>",
            "Box<dyn ::std::future::Future<Output = u8> + Send>",
        ] {
            assert_eq!(
                run_resolve_return_type(&ir, &mut cache, "types", ty, None),
                Err(ErrorKind::InvalidType),
                "{ty}",
            );
        }
    }

    #[test]
    fn test_resolve_boxed_future_type() {
        let ir = Ir::new_for_test(&["types"]);
        let mut cache = LookupCache::default();

        // `Pin` and `Box` are kept in the resolved type, rather than being collapsed into the
        // future.
        assert_eq!(
            run_resolve_type(
                &ir,
                &mut cache,
                "types",
                "::std::pin::Pin<Box<dyn ::std::future::Future<Output = u8> + Send>>",
            ),
            Ok(Type::Pin(Box::new(Type::Box(Box::new(Type::Future(
                Box::new(Type::UInt8)
            )))))),
        );
        assert_eq!(
            run_resolve_type(&ir, &mut cache, "types", "::std::pin::Pin<TestRecord>"),
            Ok(Type::Pin(Box::new(Type::Record {
                module_path: "types".into(),
                name: "TestRecord".into(),
            }))),
        );
    }

    #[test]
    fn test_resolve_boxed_future_return_type_aliases() {
        let ir = Ir::new_for_test(&["type_aliases"]);
        let mut cache = LookupCache::default();

        assert_eq!(
            run_resolve_return_type(&ir, &mut cache, "type_aliases", "U8Future", None),
            Ok(ReturnType {
                ok: Some(uniffi_meta::Type::UInt8),
                err: None,
                is_async: true,
            }),
        );
    }
}
