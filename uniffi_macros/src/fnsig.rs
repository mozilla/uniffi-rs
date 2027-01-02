/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use crate::{
    default::{default_value_metadata_calls, DefaultValue},
    export::{AsyncRuntime, DefaultMap, ExportFnArgs},
    ffiops,
    util::{
        create_metadata_items, ident_to_string, mod_path, orig_name_metadata,
        try_metadata_value_from_usize,
    },
};
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{spanned::Spanned, FnArg, Ident, Pat, Receiver, ReturnType, Type};
use uniffi_meta::PassBy;

/// Syntactic check for `&[u8]`. Matches the bare identifier `u8` only —
/// fully-qualified paths like `&[::std::primitive::u8]` or user-defined
/// type aliases named `u8` are not recognized. In practice these forms
/// are vanishingly rare for byte slice arguments.
fn is_u8_slice(ty: &Type) -> bool {
    if let Type::Slice(s) = ty {
        if let Type::Path(p) = &*s.elem {
            return p.path.is_ident("u8");
        }
    }
    false
}

pub(crate) struct FnSignature {
    pub kind: FnKind,
    pub span: Span,
    pub mod_path: String,
    // The identifier of the Rust function.
    pub ident: Ident,
    // The foreign name for this function, usually == ident.
    pub name: String,
    // Did `self.name` come from an attribute
    pub name_from_attrs: bool,
    pub is_async: bool,
    /// `true` when async-ness came from a hand-written boxed-future return type
    /// (`Pin<Box<dyn Future<Output = T>>>`) rather than the `async` keyword / `#[async_trait]`.
    /// A generated trait impl (callback interfaces) must emit a matching late-bound
    /// `fn … -> Pin<Box<dyn Future<…>>>` rather than an `#[async_trait] async fn`.
    pub desugared_async: bool,
    pub async_runtime: Option<AsyncRuntime>,
    pub receiver: Option<ReceiverArg>,
    pub args: Vec<NamedArg>,
    pub return_ty: TokenStream,
    // Does this the return type look like a result?
    // Only use this in UDL mode.
    // In general, it's not reliable because it fails for type aliases.
    pub looks_like_result: bool,
    pub docstring: String,
}

impl FnSignature {
    pub(crate) fn new_function(
        sig: syn::Signature,
        args: ExportFnArgs,
        docstring: String,
    ) -> syn::Result<Self> {
        Self::new(FnKind::Function, sig, args, docstring)
    }

    pub(crate) fn new_method(
        self_ident: Ident,
        foreign_self_ident: Ident,
        sig: syn::Signature,
        args: ExportFnArgs,
        docstring: String,
    ) -> syn::Result<Self> {
        Self::new(
            FnKind::Method {
                self_ident,
                foreign_self_ident,
            },
            sig,
            args,
            docstring,
        )
    }

    pub(crate) fn new_constructor(
        self_ident: Ident,
        foreign_self_ident: Ident,
        sig: syn::Signature,
        args: ExportFnArgs,
        docstring: String,
    ) -> syn::Result<Self> {
        Self::new(
            FnKind::Constructor {
                self_ident,
                foreign_self_ident,
            },
            sig,
            args,
            docstring,
        )
    }

    pub(crate) fn new_trait_method(
        self_ident: Ident,
        sig: syn::Signature,
        args: ExportFnArgs,
        index: u32,
        docstring: String,
    ) -> syn::Result<Self> {
        Self::new(
            FnKind::TraitMethod { self_ident, index },
            sig,
            args,
            docstring,
        )
    }

    pub(crate) fn new(
        kind: FnKind,
        sig: syn::Signature,
        mut export_fn_args: ExportFnArgs,
        docstring: String,
    ) -> syn::Result<Self> {
        let span = sig.span();
        let ident = sig.ident;
        let looks_like_result = looks_like_result(&sig.output);
        // A function is async if it is declared `async fn`, or if it manually returns a
        // boxed future such as `Pin<Box<dyn Future<Output = T> + Send>>` — the shape
        // `#[async_trait]` expands `async fn` into. Dropping the `#[async_trait]` macro and
        // the `async` modifier while returning that future by hand must still be treated as
        // an async function: the scaffolding awaits the returned value either way.
        //
        // For a real `async fn`, `syn` gives us the desugared `Output` type. To treat the
        // manual future the same way, we unwrap it here and use its `Output` as the return
        // type, so `rust_future_new::<_, #return_ty, _>` and the metadata both see `T`.
        let manual_future_output = if sig.asyncness.is_some() {
            None
        } else if let ReturnType::Type(_, ty) = &sig.output {
            future_output_type(ty)
        } else {
            None
        };
        let desugared_async = manual_future_output.is_some();
        let is_async = sig.asyncness.is_some() || desugared_async;
        let output = match (manual_future_output, sig.output) {
            (Some(inner), _) => quote! { #inner },
            (None, ReturnType::Default) => quote! { () },
            (None, ReturnType::Type(_, ty)) => quote! { #ty },
        };

        let mut input_iter = sig
            .inputs
            .into_iter()
            .map(|a| Arg::new(a, &mut export_fn_args.defaults))
            .peekable();

        let receiver = input_iter
            .next_if(|a| matches!(a, Ok(a) if a.is_receiver()))
            .map(|a| match a {
                Ok(Arg {
                    kind: ArgKind::Receiver(r),
                    ..
                }) => r,
                _ => unreachable!(),
            });
        let args = input_iter
            .map(|a| {
                a.and_then(|a| match a.kind {
                    ArgKind::Named(named) => Ok(named),
                    ArgKind::Receiver(_) => {
                        Err(syn::Error::new(a.span, "Unexpected receiver argument"))
                    }
                })
            })
            .collect::<syn::Result<Vec<_>>>()?;

        if let Some(ident) = export_fn_args.defaults.idents().first() {
            return Err(syn::Error::new(
                ident.span(),
                format!("Unknown default argument: {}", ident),
            ));
        }

        if is_async && args.iter().any(|arg| arg.pass_by.is_mut_ref()) {
            return Err(syn::Error::new(
                span,
                "`&mut [u8]` arguments are not supported in async functions: \
                 Rust may resume on another thread after the foreign caller has \
                 continued and freed or moved the buffer. Use a synchronous \
                 function, or take `Vec<u8>` / `&[u8]` instead.",
            ));
        }

        if !is_async && export_fn_args.async_runtime.is_some() {
            return Err(syn::Error::new(
                export_fn_args.async_runtime.span(),
                "Function not async".to_string(),
            ));
        }

        Ok(Self {
            kind,
            span,
            mod_path: mod_path()?,
            name_from_attrs: export_fn_args.name.is_some(),
            name: export_fn_args
                .name
                .unwrap_or_else(|| ident_to_string(&ident)),
            ident,
            is_async,
            desugared_async,
            async_runtime: export_fn_args.async_runtime,
            receiver,
            args,
            return_ty: output,
            looks_like_result,
            docstring,
        })
    }

    /// Generate a closure that tries to lift all arguments into a tuple.
    ///
    /// The closure moves all scaffolding arguments into itself and returns:
    ///   - The lifted argument tuple on success
    ///   - The field name and error on failure (`Err(&'static str, anyhow::Error>`)
    pub fn lift_closure(&self, self_lift: Option<TokenStream>) -> TokenStream {
        let v = Ident::new("v", Span::mixed_site());
        let e = Ident::new("e", Span::mixed_site());
        let arg_lifts = self.args.iter().map(|arg| {
            let ident = arg.scaffolding_ident();
            let try_lift = ffiops::try_lift(&arg.ty);
            let name = &arg.name;
            quote! {
                match #try_lift(#ident) {
                    ::std::result::Result::Ok(#v) => #v,
                    ::std::result::Result::Err(#e) => {
                        return ::std::result::Result::Err((#name, #e))
                    }
                }
            }
        });
        let all_lifts = self_lift.into_iter().chain(arg_lifts);
        quote! {
            move || ::std::result::Result::Ok((
                #(#all_lifts,)*
            ))
        }
    }

    /// Call a Rust function from a [Self::lift_closure] success.
    ///
    /// This takes an Ok value returned by `lift_closure` with the name `args` and generates
    /// a series of parameters to pass to the Rust function.
    pub fn rust_call_params(&self, self_lift: bool) -> TokenStream {
        let args = Ident::new("args", Span::mixed_site());
        let start_idx = if self_lift { 1 } else { 0 };
        let call_args = self.args.iter().enumerate().map(|(i, arg)| {
            let idx = syn::Index::from(i + start_idx);
            let ty = &arg.ty;
            match &arg.ref_type {
                None => quote! { #args.#idx },
                Some(ref_type) if arg.pass_by.is_mut_ref() => quote! {
                    <#ty as ::std::borrow::BorrowMut<#ref_type>>::borrow_mut(&mut #args.#idx)
                },
                Some(ref_type) => quote! {
                    <#ty as ::std::borrow::Borrow<#ref_type>>::borrow(&#args.#idx)
                },
            }
        });
        quote! { #(#call_args),* }
    }

    pub fn require_receiver(&self) -> syn::Result<ReceiverArg> {
        self.receiver
            .clone()
            .ok_or_else(|| syn::Error::new(self.span, "Expected receiver argument"))
    }

    /// Parameters expressions for each of our arguments
    pub fn params(&self) -> impl Iterator<Item = TokenStream> + '_ {
        self.args.iter().map(NamedArg::param)
    }

    /// Name of the scaffolding function to generate for this function
    pub fn scaffolding_fn_ident(&self) -> syn::Result<Ident> {
        let name = &self.name;
        let name = match &self.kind {
            FnKind::Function => uniffi_meta::fn_symbol_name(&self.mod_path, name),
            FnKind::Method {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                uniffi_meta::method_symbol_name(&self.mod_path, &object_name, name)
            }
            FnKind::TraitMethod { self_ident, .. } => {
                uniffi_meta::method_symbol_name(&self.mod_path, &ident_to_string(self_ident), name)
            }
            FnKind::Constructor {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                uniffi_meta::constructor_symbol_name(&self.mod_path, &object_name, name)
            }
        };
        Ok(Ident::new(&name, Span::call_site()))
    }

    /// Scaffolding parameters expressions for each of our arguments
    pub fn scaffolding_param_names(&self) -> impl Iterator<Item = TokenStream> + '_ {
        self.args.iter().map(|a| {
            let ident = a.scaffolding_ident();
            quote! { #ident }
        })
    }

    pub fn scaffolding_param_types(&self) -> impl Iterator<Item = TokenStream> + '_ {
        self.args.iter().map(|a| ffiops::lift_type(&a.ty))
    }

    /// Generate metadata items for this function
    pub(crate) fn metadata_expr(&self) -> syn::Result<TokenStream> {
        let Self {
            name,
            name_from_attrs,
            return_ty,
            is_async,
            docstring,
            ..
        } = &self;
        let args_len = try_metadata_value_from_usize(
            // Use param_lifts to calculate this instead of sig.inputs to avoid counting any self
            // params
            self.args.len(),
            "UniFFI limits functions to u32::MAX arguments",
        )?;
        let arg_metadata_calls = self
            .args
            .iter()
            .map(NamedArg::arg_metadata)
            .collect::<syn::Result<Vec<_>>>()?;

        let type_id_meta = ffiops::type_id_meta(return_ty);

        let orig_name = orig_name_metadata(*name_from_attrs, &self.ident);
        match &self.kind {
            FnKind::Function => Ok(quote! {
                ::uniffi::MetadataBuffer::from_code(::uniffi::metadata::codes::FUNC)
                    .concat_str(module_path!())
                    .concat_str(#name)
                    #orig_name
                    .concat_bool(#is_async)
                    .concat_u32(#args_len)
                    #(#arg_metadata_calls)*
                    .concat(#type_id_meta)
                    .concat_long_str(#docstring)
            }),

            FnKind::Method {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                Ok(quote! {
                    ::uniffi::MetadataBuffer::from_code(::uniffi::metadata::codes::METHOD)
                        .concat_str(module_path!())
                        .concat_str(#object_name)
                        .concat_str(#name)
                        #orig_name
                        .concat_bool(#is_async)
                        .concat_u32(#args_len)
                        #(#arg_metadata_calls)*
                        .concat(#type_id_meta)
                        .concat_long_str(#docstring)
                })
            }

            FnKind::TraitMethod { self_ident, index } => {
                let object_name = ident_to_string(self_ident);
                Ok(quote! {
                    ::uniffi::MetadataBuffer::from_code(::uniffi::metadata::codes::TRAIT_METHOD)
                        .concat_str(module_path!())
                        .concat_str(#object_name)
                        .concat_u32(#index)
                        .concat_str(#name)
                        #orig_name
                        .concat_bool(#is_async)
                        .concat_u32(#args_len)
                        #(#arg_metadata_calls)*
                        .concat(#type_id_meta)
                        .concat_long_str(#docstring)
                })
            }

            FnKind::Constructor {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                Ok(quote! {
                    ::uniffi::MetadataBuffer::from_code(::uniffi::metadata::codes::CONSTRUCTOR)
                        .concat_str(module_path!())
                        .concat_str(#object_name)
                        .concat_str(#name)
                        #orig_name
                        .concat_bool(#is_async)
                        .concat_u32(#args_len)
                        #(#arg_metadata_calls)*
                        .concat(#type_id_meta)
                        .concat_long_str(#docstring)
                })
            }
        }
    }

    pub(crate) fn metadata_items(&self) -> syn::Result<TokenStream> {
        let Self { name, .. } = &self;
        match &self.kind {
            FnKind::Function => Ok(create_metadata_items(
                "func",
                name,
                self.metadata_expr()?,
                Some(self.checksum_symbol_name()),
            )),

            FnKind::Method {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                Ok(create_metadata_items(
                    "method",
                    &format!("{object_name}_{name}"),
                    self.metadata_expr()?,
                    Some(self.checksum_symbol_name()),
                ))
            }

            FnKind::TraitMethod { self_ident, .. } => {
                let object_name = ident_to_string(self_ident);
                Ok(create_metadata_items(
                    "method",
                    &format!("{object_name}_{name}"),
                    self.metadata_expr()?,
                    Some(self.checksum_symbol_name()),
                ))
            }

            FnKind::Constructor {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                Ok(create_metadata_items(
                    "constructor",
                    &format!("{object_name}_{name}"),
                    self.metadata_expr()?,
                    Some(self.checksum_symbol_name()),
                ))
            }
        }
    }

    pub(crate) fn checksum_symbol_name(&self) -> String {
        let name = &self.name;
        match &self.kind {
            FnKind::Function => uniffi_meta::fn_checksum_symbol_name(&self.mod_path, name),
            FnKind::Method {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                uniffi_meta::method_checksum_symbol_name(&self.mod_path, &object_name, name)
            }
            FnKind::TraitMethod { self_ident, .. } => uniffi_meta::method_checksum_symbol_name(
                &self.mod_path,
                &ident_to_string(self_ident),
                name,
            ),
            FnKind::Constructor {
                foreign_self_ident, ..
            } => {
                let object_name = ident_to_string(foreign_self_ident);
                uniffi_meta::constructor_checksum_symbol_name(&self.mod_path, &object_name, name)
            }
        }
    }

    /// True if any argument is a `&mut [u8]`. Used to decide whether the
    /// lifted argument tuple must be bound as `mut` (so `BorrowMut` works).
    pub fn has_mut_ref_bytes(&self) -> bool {
        self.args.iter().any(|arg| arg.pass_by.is_mut_ref())
    }
}

/// Find a compatible future output type (`Pin<Box<dyn Future<Output = T> + Send>>`),
/// or return `None` it none was found.
///
/// This matches the return type generated by `async_trait`.
pub fn future_output_type(ty: &Type) -> Option<Type> {
    let Type::Path(path) = &ty else {
        return None;
    };

    // First part of the path must be 'Pin'
    let segment = &path.path.segments.last()?;
    if segment.ident != "Pin" {
        return None;
    }

    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };

    // Which wraps a generic argument that's another path
    let path = args.args.iter().find_map(|arg| match arg {
        syn::GenericArgument::Type(Type::Path(second_path)) => Some(second_path),
        _ => None,
    })?;

    // Then we should have a `Box`
    let segment = path.path.segments.last()?;
    if segment.ident != "Box" {
        return None;
    }

    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };

    // And then we should have a `dyn Future` as its generic arg
    let trait_obj = args.args.iter().find_map(|arg| match arg {
        syn::GenericArgument::Type(Type::TraitObject(trait_obj)) => Some(trait_obj),
        _ => None,
    })?;

    // Find inner `Output` type inside `Future`
    extract_bound_future_output(trait_obj.bounds.iter())
}

/// Find a `Future<Output = T>` trait bound among `bounds` and return its `Output` type.
fn extract_bound_future_output<'a>(
    bounds: impl Iterator<Item = &'a syn::TypeParamBound>,
) -> Option<Type> {
    for bound in bounds {
        let syn::TypeParamBound::Trait(trait_bound) = bound else {
            continue;
        };
        let Some(segment) = trait_bound.path.segments.last() else {
            continue;
        };
        if segment.ident != "Future" {
            continue;
        }
        if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
            if let Some(output) = assoc_output(args) {
                return Some(output);
            }
        }
    }
    None
}

/// Extract the `T` from an `Output = T` associated-type binding, if present.
fn assoc_output(args: &syn::AngleBracketedGenericArguments) -> Option<Type> {
    args.args.iter().find_map(|arg| match arg {
        syn::GenericArgument::AssocType(assoc) if assoc.ident == "Output" => Some(assoc.ty.clone()),
        _ => None,
    })
}

pub(crate) struct Arg {
    pub(crate) span: Span,
    pub(crate) kind: ArgKind,
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum ArgKind {
    Receiver(ReceiverArg),
    Named(NamedArg),
}

impl Arg {
    fn new(syn_arg: FnArg, defaults: &mut DefaultMap) -> syn::Result<Self> {
        let span = syn_arg.span();
        let kind = match syn_arg {
            FnArg::Typed(p) => match *p.pat {
                Pat::Ident(i) => Ok(ArgKind::Named(NamedArg::new(i.ident, &p.ty, defaults)?)),
                _ => Err(syn::Error::new_spanned(p, "Argument name missing")),
            },
            FnArg::Receiver(receiver) => Ok(ArgKind::Receiver(ReceiverArg::from(receiver))),
        }?;

        Ok(Self { span, kind })
    }

    pub(crate) fn is_receiver(&self) -> bool {
        matches!(self.kind, ArgKind::Receiver(_))
    }
}

#[derive(Clone)]
pub(crate) enum ReceiverArg {
    Ref,
    Arc,
}

impl From<Receiver> for ReceiverArg {
    fn from(receiver: Receiver) -> Self {
        if let Type::Path(p) = *receiver.ty {
            if let Some(segment) = p.path.segments.last() {
                // This comparison will fail if a user uses a typedef for Arc.  Maybe we could
                // implement some system like TYPE_ID_META to figure this out from the type system.
                // However, this seems good enough for now.
                if segment.ident == "Arc" {
                    return ReceiverArg::Arc;
                }
            }
        }
        Self::Ref
    }
}

pub(crate) struct NamedArg {
    pub(crate) ident: Ident,
    pub(crate) name: String,
    pub(crate) ty: TokenStream,
    pub(crate) ref_type: Option<Type>,
    /// How the argument is passed. `MutRef` is only used for `&mut [u8]`, and
    /// any borrow implies `ref_type` is `Some(_)`.
    pub(crate) pass_by: PassBy,
    pub(crate) default: Option<DefaultValue>,
}

impl NamedArg {
    pub(crate) fn new(ident: Ident, ty: &Type, defaults: &mut DefaultMap) -> syn::Result<Self> {
        Ok(match ty {
            Type::Reference(r) => {
                let inner = &r.elem;
                let is_mut_u8_slice = r.mutability.is_some() && is_u8_slice(inner);
                let ty = if is_mut_u8_slice {
                    quote! { ::uniffi::ForeignBytesMut }
                } else if is_u8_slice(inner) {
                    quote! { ::uniffi::ForeignBytes }
                } else {
                    ffiops::lift_ref_type(inner)
                };
                Self {
                    name: ident_to_string(&ident),
                    ty,
                    ref_type: Some(*inner.clone()),
                    pass_by: if is_mut_u8_slice {
                        PassBy::MutRef
                    } else {
                        PassBy::ref_()
                    },
                    default: defaults.remove(&ident),
                    ident,
                }
            }
            _ => Self {
                name: ident_to_string(&ident),
                ty: quote! { #ty },
                ref_type: None,
                pass_by: PassBy::Value,
                default: defaults.remove(&ident),
                ident,
            },
        })
    }

    /// Generate the parameter for this Arg
    pub(crate) fn param(&self) -> TokenStream {
        let ident = &self.ident;
        let ty = &self.ty;
        quote! { #ident: #ty }
    }

    /// Name of the scaffolding function's parameter for this Arg
    ///
    /// This is prefixed, otherwise an argument with the same name as the exported function would
    /// shadow it in the scaffolding function.
    pub(crate) fn scaffolding_ident(&self) -> Ident {
        Ident::new(&format!("uniffi_{}", self.name), self.ident.span())
    }

    pub(crate) fn arg_metadata(&self) -> syn::Result<TokenStream> {
        let name = &self.name;
        let type_id_meta = ffiops::type_id_meta(&self.ty);
        let default_calls = default_value_metadata_calls(&self.default)?;
        // Encoded as two bools for wire-format compatibility: any borrow sets
        // `by_ref`, and `&mut [u8]` additionally sets `by_mut_ref`.
        let by_ref = self.pass_by.is_borrowed();
        let by_mut_ref = self.pass_by.is_mut_ref();
        Ok(quote! {
            .concat_str(#name)
            .concat(#type_id_meta)
            .concat_bool(#by_ref)
            .concat_bool(#by_mut_ref)
            #default_calls
        })
    }
}

fn looks_like_result(return_type: &ReturnType) -> bool {
    if let ReturnType::Type(_, ty) = return_type {
        if let Type::Path(p) = &**ty {
            if let Some(seg) = p.path.segments.last() {
                if seg.ident == "Result" {
                    return true;
                }
            }
        }
    }

    false
}

#[derive(Debug)]
pub(crate) enum FnKind {
    Function,
    Constructor {
        self_ident: Ident,
        foreign_self_ident: Ident,
    },
    Method {
        self_ident: Ident,
        foreign_self_ident: Ident,
    },
    TraitMethod {
        self_ident: Ident,
        index: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::ToTokens;

    /// Render `future_output_type` of `ty` back to a normalized token string, or `None`.
    fn future_output(ty: &str) -> Option<String> {
        let ty: Type = syn::parse_str(ty).unwrap();
        future_output_type(&ty).map(|out| out.to_token_stream().to_string())
    }

    #[test]
    fn test_plain_types_are_not_futures() {
        assert_eq!(future_output("String"), None);
        assert_eq!(future_output("Vec<u8>"), None);
        // `Box` of a non-future must not be mistaken for a boxed future.
        assert_eq!(future_output("Box<dyn Display>"), None);
    }

    #[test]
    fn test_boxed_futures_are_unwrapped() {
        // The shape `#[async_trait]` expands `async fn ... -> String` into.
        assert_eq!(
            future_output("Pin<Box<dyn Future<Output = String> + Send + 'a>>"),
            Some("String".into())
        );
        // Fully-qualified paths for `Pin` and `Future`.
        assert_eq!(
            future_output("::core::pin::Pin<Box<dyn ::core::future::Future<Output = u8> + Send>>"),
            Some("u8".into())
        );
        // `Output = ()` unwraps to the unit type.
        assert_eq!(
            future_output("Pin<Box<dyn Future<Output = ()> + Send>>"),
            Some("()".into())
        );
        // Without the `Pin` wrapper we don't consider the type to be a compatible future.
        assert_eq!(future_output("Box<dyn Future<Output = Arc<Self>>>"), None);
        // `impl Future` won't match either.
        assert_eq!(future_output("impl Future<Output = i64>"), None);
    }
}
