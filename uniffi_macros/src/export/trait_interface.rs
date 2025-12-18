/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use proc_macro2::{Ident, Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::ItemTrait;

use uniffi_meta::{ObjectImpl, TraitKind};

use crate::{
    export::{
        attributes::ExportTraitArgs, callback_interface, gen_method_scaffolding, item::ImplItem,
    },
    ffiops,
    object::interface_meta_static_var,
    util::{ident_to_string, tagged_impl_header, wasm_single_threaded_annotation},
};

pub(super) fn gen_trait_scaffolding(
    mod_path: &str,
    args: ExportTraitArgs,
    self_ident: Ident,
    items: Vec<ImplItem>,
    udl_mode: bool,
    trait_kind: TraitKind,
    docstring: String,
) -> syn::Result<TokenStream> {
    // Note: `remote` traits can't have foreign impls; `ExportItem::from_trait` rejects that.
    let remote = args.remote.is_some();
    let trait_impl = trait_kind.has_foreign().then(|| {
        callback_interface::trait_impl(mod_path, &self_ident, &items, true)
            .unwrap_or_else(|e| e.into_compile_error())
    });

    let mut helper_fn_tokens = TokenStream::default();
    helper_fn_tokens.extend(helper_fns(mod_path, &self_ident));
    #[cfg(feature = "pointer-ffi")]
    helper_fn_tokens.extend(helper_fns_pointer_ffi(mod_path, &self_ident));

    let impl_tokens: TokenStream = items
        .into_iter()
        .map(|item| match item {
            ImplItem::Method(sig) => {
                gen_method_scaffolding(sig, args.async_runtime.as_ref(), udl_mode, None)
            }
            _ => unreachable!("traits have no constructors"),
        })
        .collect::<syn::Result<_>>()?;

    let meta_static_var = (!udl_mode).then(|| {
        // We don't support renaming traits, so this is always false
        let orig_name_metadata = quote! {
            .concat_bool(false)
        };

        interface_meta_static_var(
            &ident_to_string(&self_ident),
            orig_name_metadata,
            ObjectImpl::Trait(trait_kind),
            docstring.as_str(),
        )
        .unwrap_or_else(syn::Error::into_compile_error)
    });
    let ffi_converter_tokens = ffi_converter(&self_ident, trait_kind, remote);

    Ok(quote_spanned! { self_ident.span() =>
        #meta_static_var
        #helper_fn_tokens
        #trait_impl
        #impl_tokens
        #ffi_converter_tokens
    })
}

fn helper_fns(mod_path: &str, self_ident: &Ident) -> TokenStream {
    let trait_name = ident_to_string(self_ident);
    let clone_fn_ident = Ident::new(
        &uniffi_meta::clone_fn_symbol_name(mod_path, &trait_name),
        Span::call_site(),
    );
    let free_fn_ident = Ident::new(
        &uniffi_meta::free_fn_symbol_name(mod_path, &trait_name),
        Span::call_site(),
    );
    quote! {
        #[doc(hidden)]
        #[unsafe(no_mangle)]
        /// Clone a pointer to this object type
        ///
        /// Safety: Only pass pointers returned by a UniFFI call.  Do not pass pointers that were
        /// passed to the free function.
        pub unsafe extern "C" fn #clone_fn_ident(
            handle: ::uniffi::ffi::Handle,
            call_status: &mut ::uniffi::RustCallStatus
        ) -> ::uniffi::ffi::Handle {
            ::uniffi::deps::trace!("clonining trait: {} ({:?})", #trait_name, handle);
            ::uniffi::rust_call(call_status, || {
                unsafe {
                    ::std::result::Result::Ok(
                        handle.clone_arc_handle::<::std::sync::Arc<dyn #self_ident>>()
                    )
                }
            })
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        /// Free a pointer to this object type
        ///
        /// Safety: Only pass pointers returned by a UniFFI call.  Do not pass pointers that were
        /// passed to the free function.
        ///
        /// Note: clippy doesn't complain about this being unsafe, but it definitely is since it
        /// calls `Box::from_raw`.
        pub unsafe extern "C" fn #free_fn_ident(
            handle: ::uniffi::ffi::Handle,
            call_status: &mut ::uniffi::RustCallStatus
        ) {
            ::uniffi::deps::trace!("freeing trait: {} ({:?})", #trait_name, handle);
            ::uniffi::rust_call(call_status, || {
                ::std::mem::drop(unsafe {
                    handle.into_arc::<::std::sync::Arc<dyn #self_ident>>()
                });
                ::std::result::Result::Ok(())
            });
        }
    }
}

#[cfg(feature = "pointer-ffi")]
fn helper_fns_pointer_ffi(mod_path: &str, self_ident: &Ident) -> TokenStream {
    let trait_name = ident_to_string(self_ident);
    let clone_fn_ident = Ident::new(
        &uniffi_meta::pointer_ffi_symbol_name(&uniffi_meta::clone_fn_symbol_name(
            mod_path,
            &trait_name,
        )),
        Span::call_site(),
    );
    let free_fn_ident = Ident::new(
        &uniffi_meta::pointer_ffi_symbol_name(&uniffi_meta::free_fn_symbol_name(
            mod_path,
            &trait_name,
        )),
        Span::call_site(),
    );
    quote! {
        #[doc(hidden)]
        #[unsafe(no_mangle)]
        /// Clone a pointer to this object type
        ///
        /// Safety: Only pass pointers returned by a UniFFI call.  Do not pass pointers that were
        /// passed to the free function.
        pub unsafe extern "C" fn #clone_fn_ident(ffi_buffer: *mut u8) {
            let mut args_buf = ::std::slice::from_raw_parts(ffi_buffer, ::uniffi::ffi_buffer_size!((::uniffi::Handle)));
            let handle = <::uniffi::Handle as ::uniffi::FfiSerialize>::read(&mut args_buf);
            ::uniffi::deps::trace!("{}.clone ({:?})", #trait_name, handle);
            let cloned = handle.clone_arc_handle::<::std::sync::Arc<dyn #self_ident>>();

            let mut return_buf = ::std::slice::from_raw_parts_mut(ffi_buffer, ::uniffi::ffi_buffer_size!((::uniffi::Handle)));
            <::uniffi::Handle as ::uniffi::FfiSerialize>::write(&mut return_buf, cloned);
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        /// Free a pointer to this object type
        ///
        /// Safety: Only pass pointers returned by a UniFFI call.  Do not pass pointers that were
        /// passed to the free function.
        ///
        /// Note: clippy doesn't complain about this being unsafe, but it definitely is since it
        /// calls `Box::from_raw`.
        pub unsafe extern "C" fn #free_fn_ident(ffi_buffer: *mut u8) {
            let mut args_buf = ::std::slice::from_raw_parts(ffi_buffer, ::uniffi::ffi_buffer_size!((::uniffi::Handle)));
            let handle = <::uniffi::Handle as ::uniffi::FfiSerialize>::read(&mut args_buf);
            ::uniffi::deps::trace!("{}.free ({:?})", #trait_name, handle);
            ::std::mem::drop(unsafe {
                handle.into_arc::<::std::sync::Arc<dyn #self_ident>>()
            });
        }
    }
}

pub(crate) fn ffi_converter(
    trait_ident: &Ident,
    trait_kind: TraitKind,
    remote: bool,
) -> TokenStream {
    let impl_spec = tagged_impl_header("FfiConverterArc", &quote! { dyn #trait_ident }, remote);
    let lift_ref_impl_spec = tagged_impl_header("LiftRef", &quote! { dyn #trait_ident }, remote);
    // Implement `TypeId` for `dyn Trait` directly.  This is what we use to lookup the type ID for
    // objects that implement the trait.
    let type_id_impl_spec = tagged_impl_header("TypeId", &quote! { dyn #trait_ident }, remote);
    let trait_name = ident_to_string(trait_ident);
    let construct_dyn_trait = callback_interface::construct_dyn_trait(
        &trait_name,
        quote! { ::std::sync::Arc },
        quote! { handle.as_raw() },
    );
    let try_lift = match trait_kind {
        TraitKind::RustOnly => {
            // The trait can only be implemented by Rust.
            // `try_lift` can assume the Rust-generated case.
            quote! {
                fn try_lift(handle: Self::FfiType) -> ::uniffi::deps::anyhow::Result<::std::sync::Arc<Self>> {
                    use ::std::clone::Clone;
                    let obj: ::std::sync::Arc<::std::sync::Arc<dyn #trait_ident>> = unsafe {
                        handle.into_arc()
                    };
                    ::std::result::Result::Ok((*obj).clone())
                }
            }
        }
        TraitKind::Both => {
            // The trait can be implemented by both Rust and the foreign side.
            // `try_lift` needs to handle both cases
            quote! {
                fn try_lift(handle: Self::FfiType) -> ::uniffi::deps::anyhow::Result<::std::sync::Arc<Self>> {
                    if handle.is_foreign() {
                        // Handle was generated by the foreign side.
                        // Construct a new instance of our struct that implements the trait using the handle and the registered vtable.
                        ::std::result::Result::Ok(#construct_dyn_trait)
                    } else {
                        // Handle was generated by the Rust side.
                        // Reconstruct the double-wrapped arc that we lowered.
                        use ::std::clone::Clone;
                        // Note: handle is for a double-wrapped arc
                        // https://mozilla.github.io/uniffi-rs/latest/internals/object_references.html
                        let obj: ::std::sync::Arc<::std::sync::Arc<dyn #trait_ident>> = unsafe {
                            handle.into_arc()
                        };
                        // We have a `Arc<Arc<dyn #trait_ident>>>`, but we need to return an `Arc<dyn #trait_ident>`
                        // Unfortunately, Rust won't cast the double-arc to a single-arc trait object.
                        // So we have to clone the inner arc and return that.
                        ::std::result::Result::Ok((*obj).clone())
                    }
                }
            }
        }
        TraitKind::ForeignOnly => {
            // The trait is only implemented by the foreign side.
            // All handles are foreign-generated.
            quote! {
                fn try_lift(handle: Self::FfiType) -> ::uniffi::deps::anyhow::Result<::std::sync::Arc<Self>> {
                    ::std::result::Result::Ok(#construct_dyn_trait)
                }
            }
        }
    };
    // Wrap `obj` in a second arc and create the handle from that.
    // https://mozilla.github.io/uniffi-rs/latest/internals/object_references.html
    let lower_rust_obj = quote! {
        {
            use ::std::sync::Arc;
            let obj: Arc<Arc<dyn #trait_ident>> = Arc::new(obj);
            ::uniffi::ffi::Handle::from_arc(obj)
        }
    };
    let lower = if trait_kind.has_foreign() {
        // `obj` may store a foreign-generated handle, which we can return directly.
        // `uniffi_foreign_handle` is the hidden trait method added by `alter_trait`.
        quote! {
            fn lower(obj: ::std::sync::Arc<Self>) -> Self::FfiType {
                match obj.uniffi_foreign_handle() {
                    // `uniffi_foreign_handle` cloned the handle for us.
                    ::std::option::Option::Some(handle) => handle,
                    // Obj is a Rust-implemented trait.
                    ::std::option::Option::None => #lower_rust_obj
                }
            }
        }
    } else {
        // Only Rust implements the trait, so there's never a foreign handle to return. This
        // also means we don't need the `uniffi_foreign_handle` method in this case,
        // which is what makes remote traits possible.
        quote! {
            fn lower(obj: ::std::sync::Arc<Self>) -> Self::FfiType #lower_rust_obj
        }
    };
    let trait_kind_code = match trait_kind {
        TraitKind::RustOnly => quote! { ::uniffi::metadata::codes::TRAIT_KIND_RUST_ONLY },
        TraitKind::Both => quote! { ::uniffi::metadata::codes::TRAIT_KIND_BOTH },
        TraitKind::ForeignOnly => quote! { ::uniffi::metadata::codes::TRAIT_KIND_FOREIGN_ONLY },
    };
    let lower_self = ffiops::lower(quote! { ::std::sync::Arc<Self> });
    let try_lift_self = ffiops::try_lift(quote! { ::std::sync::Arc<Self> });
    let single_threaded_annotation = wasm_single_threaded_annotation();

    quote! {
        // All traits must be `Sync + Send`. The generated scaffolding will fail to compile
        // if they are not, but unfortunately it fails with an unactionably obscure error message.
        // By asserting the requirement explicitly, we help Rust produce a more scrutable error message
        // and thus help the user debug why the requirement isn't being met.
        #single_threaded_annotation
        ::uniffi::deps::static_assertions::assert_impl_all!(
            dyn #trait_ident: ::core::marker::Sync, ::core::marker::Send
        );

        // We're going to be casting raw pointers to `u64` values to pass them across the FFI.
        // Ensure that we're not on some 128-bit machine where this would overflow.
        ::uniffi::deps::static_assertions::const_assert!(::std::mem::size_of::<*const ()>() <= 8);

        unsafe #impl_spec {
            type FfiType = ::uniffi::ffi::Handle;

            #lower

            #try_lift

            fn write(obj: ::std::sync::Arc<Self>, buf: &mut ::std::vec::Vec<u8>) {
                ::uniffi::deps::bytes::BufMut::put_u64(
                    buf,
                    #lower_self(obj).as_raw()
                );
            }

            fn try_read(buf: &mut &[u8]) -> ::uniffi::Result<::std::sync::Arc<Self>> {
                ::uniffi::check_remaining(buf, 8)?;
                #try_lift_self(::uniffi::ffi::Handle::from_raw_unchecked(::uniffi::deps::bytes::Buf::get_u64(buf)))
            }

            #[allow(clippy::large_const_arrays)]
            const TYPE_ID_META: ::uniffi::MetadataBuffer = ::uniffi::MetadataBuffer::from_code(::uniffi::metadata::codes::TYPE_TRAIT_INTERFACE)
                .concat_str(module_path!())
                .concat_str(#trait_name)
                .concat_value(#trait_kind_code);
        }

        #[doc(hidden)]
        #[automatically_derived]
        #type_id_impl_spec {
            #[allow(clippy::large_const_arrays)]
            const TYPE_ID_META: ::uniffi::MetadataBuffer = ::uniffi::MetadataBuffer::from_code(::uniffi::metadata::codes::TYPE_TRAIT_INTERFACE)
                .concat_str(module_path!())
                .concat_str(#trait_name)
                .concat_value(#trait_kind_code);
        }

        unsafe #lift_ref_impl_spec {
            type LiftType = ::std::sync::Arc<dyn #trait_ident>;
        }
    }
}

pub fn alter_trait(item: &ItemTrait) -> TokenStream {
    let ItemTrait {
        attrs,
        vis,
        unsafety,
        auto_token,
        trait_token,
        ident,
        generics,
        colon_token,
        supertraits,
        items,
        ..
    } = item;

    quote! {
        #(#attrs)*
        #vis #unsafety #auto_token #trait_token #ident #generics #colon_token #supertraits {
            #(#items)*

            #[doc(hidden)]
            fn uniffi_foreign_handle(&self) -> ::std::option::Option<::uniffi::Handle> {
                ::std::option::Option::None
            }
        }
    }
}
