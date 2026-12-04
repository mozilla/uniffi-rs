/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn sync_fn_scaffolding_locals(
    call_status: i32,
    uniffi_lift_args: i32,
    result: i32,
    uniffi_args: i32,
    uniffi_result: i32,
    uniffi_lowered_return: i32,
) -> i32 {
    call_status + uniffi_lift_args + result + uniffi_args + uniffi_result + uniffi_lowered_return
}

#[uniffi::export]
pub fn sync_fn_error_and_lift_locals(arg_name: i32, error: i32, v: i32, e: i32) -> i32 {
    arg_name + error + v + e
}

#[uniffi::export]
pub fn sync_fn_mut_bytes(call_status: i32, uniffi_args: &mut [u8], uniffi_result: i32) -> i32 {
    if let Some(first) = uniffi_args.first_mut() {
        *first = first.wrapping_add(1);
    }
    call_status + uniffi_result
}

#[uniffi::export]
pub fn call_status(x: i32) -> i32 {
    x
}

#[uniffi::export]
pub fn uniffi_lift_args(x: i32) -> i32 {
    x
}

#[uniffi::export]
pub fn uniffi_args(x: i32) -> i32 {
    x
}

#[uniffi::export]
pub fn uniffi_result(x: i32) -> i32 {
    x
}

#[uniffi::export]
pub async fn async_fn_scaffolding_locals(
    uniffi_lifted_args: i32,
    uniffi_args: i32,
    uniffi_result: i32,
    arg_name: i32,
    error: i32,
) -> i32 {
    uniffi_lifted_args + uniffi_args + uniffi_result + arg_name + error
}

#[uniffi::export]
pub async fn async_fn_lift_locals(v: i32, e: i32, call_status: i32) -> i32 {
    v + e + call_status
}

#[derive(uniffi::Object)]
pub struct HygieneObject {
    base: i32,
}

#[uniffi::export]
impl HygieneObject {
    #[uniffi::constructor]
    pub fn new(
        call_status: i32,
        uniffi_lift_args: i32,
        result: i32,
        uniffi_args: i32,
        uniffi_result: i32,
        uniffi_lowered_return: i32,
    ) -> Self {
        Self {
            base: call_status
                + uniffi_lift_args
                + result
                + uniffi_args
                + uniffi_result
                + uniffi_lowered_return,
        }
    }

    #[uniffi::constructor]
    pub async fn new_async(
        uniffi_lifted_args: i32,
        uniffi_args: i32,
        uniffi_result: i32,
        arg_name: i32,
        error: i32,
    ) -> Self {
        Self {
            base: uniffi_lifted_args + uniffi_args + uniffi_result + arg_name + error,
        }
    }

    pub fn sync_method(
        &self,
        uniffi_self_lowered: i32,
        call_status: i32,
        uniffi_args: i32,
        uniffi_result: i32,
        uniffi_lift_args: i32,
        uniffi_lowered_return: i32,
    ) -> i32 {
        self.base
            + uniffi_self_lowered
            + call_status
            + uniffi_args
            + uniffi_result
            + uniffi_lift_args
            + uniffi_lowered_return
    }

    pub fn sync_method_arc(
        self: Arc<Self>,
        uniffi_self_lowered: i32,
        call_status: i32,
        uniffi_args: i32,
        uniffi_result: i32,
    ) -> i32 {
        self.base + uniffi_self_lowered + call_status + uniffi_args + uniffi_result
    }

    pub async fn async_method(
        &self,
        uniffi_self_lowered: i32,
        uniffi_lifted_args: i32,
        uniffi_args: i32,
        uniffi_result: i32,
        arg_name: i32,
        error: i32,
    ) -> i32 {
        self.base
            + uniffi_self_lowered
            + uniffi_lifted_args
            + uniffi_args
            + uniffi_result
            + arg_name
            + error
    }
}

#[uniffi::export]
pub trait RustTrait: Send + Sync {
    fn sync_trait_method(
        &self,
        uniffi_self_lowered: i32,
        call_status: i32,
        uniffi_args: i32,
        uniffi_result: i32,
    ) -> i32;

    fn sync_trait_method_arc(self: Arc<Self>, uniffi_self_lowered: i32, call_status: i32) -> i32;
}

#[uniffi::export(with_foreign)]
pub trait ForeignSyncTrait: Send + Sync {
    fn callback_locals(
        &self,
        vtable: i32,
        uniffi_call_status: i32,
        uniffi_return_value: i32,
    ) -> i32;

    fn vtable_params(
        &self,
        uniffi_handle: i32,
        uniffi_out_return: i32,
        uniffi_out_call_status: i32,
    ) -> i32;

    fn scaffolding_params(
        &self,
        uniffi_self_lowered: i32,
        call_status: i32,
        uniffi_args: i32,
        uniffi_result: i32,
    ) -> i32;

    fn arc_receiver(
        self: Arc<Self>,
        uniffi_self_lowered: i32,
        vtable: i32,
        uniffi_call_status: i32,
        uniffi_handle: i32,
    ) -> i32;
}

#[uniffi::export(with_foreign)]
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait ForeignAsyncTrait: Send + Sync {
    async fn async_callback_locals(
        &self,
        vtable: i32,
        uniffi_future_callback: i32,
        uniffi_future_callback_data: i32,
        uniffi_foreign_future_dropped_callback: i32,
    ) -> i32;

    async fn async_vtable_params(
        &self,
        uniffi_handle: i32,
        uniffi_callback: i32,
        uniffi_callback_data: i32,
        uniffi_out_dropped_callback: i32,
    ) -> i32;

    async fn async_scaffolding_params(
        &self,
        uniffi_self_lowered: i32,
        uniffi_lifted_args: i32,
        uniffi_args: i32,
        uniffi_result: i32,
    ) -> i32;
}

#[uniffi::export(callback_interface)]
pub trait SyncCallback: Send + Sync {
    fn callback_locals(
        &self,
        vtable: i32,
        uniffi_call_status: i32,
        uniffi_return_value: i32,
    ) -> i32;

    fn vtable_params(
        &self,
        uniffi_handle: i32,
        uniffi_out_return: i32,
        uniffi_out_call_status: i32,
    ) -> i32;
}

#[uniffi::export(callback_interface)]
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait AsyncCallback: Send + Sync {
    async fn async_callback_locals(
        &self,
        vtable: i32,
        uniffi_future_callback: i32,
        uniffi_future_callback_data: i32,
        uniffi_foreign_future_dropped_callback: i32,
    ) -> i32;

    async fn async_vtable_params(
        &self,
        uniffi_handle: i32,
        uniffi_callback: i32,
        uniffi_callback_data: i32,
        uniffi_out_dropped_callback: i32,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::NonNull;
    use uniffi::{ForeignBytesMut, Handle, Lift, RustCallStatus, RustCallStatusCode};

    extern "C" fn noop_free(_handle: u64) {}

    extern "C" fn noop_clone(handle: u64) -> u64 {
        handle
    }

    extern "C" fn sum_three_args(
        _handle: u64,
        a: i32,
        b: i32,
        c: i32,
        out_return: &mut i32,
        _out_status: &mut RustCallStatus,
    ) {
        *out_return = a + b + c;
    }

    extern "C" fn sum_four_args(
        _handle: u64,
        a: i32,
        b: i32,
        c: i32,
        d: i32,
        out_return: &mut i32,
        _out_status: &mut RustCallStatus,
    ) {
        *out_return = a + b + c + d;
    }

    #[test]
    fn test_sync_free_function_scaffolding() {
        let mut status = RustCallStatus::default();
        let ret = uniffi_uniffi_regression_macro_hygiene_fn_func_sync_fn_scaffolding_locals(
            1,
            2,
            4,
            8,
            16,
            32,
            &mut status,
        );
        assert_eq!(status.code, RustCallStatusCode::Success);
        assert_eq!(ret, 63);

        let mut buf = vec![41u8, 2];
        let fbuf = unsafe { ForeignBytesMut::from_raw_parts(buf.as_mut_ptr(), 2) };
        let mut status = RustCallStatus::default();
        let ret = uniffi_uniffi_regression_macro_hygiene_fn_func_sync_fn_mut_bytes(
            10,
            fbuf,
            20,
            &mut status,
        );
        assert_eq!(status.code, RustCallStatusCode::Success);
        assert_eq!(ret, 30);
        assert_eq!(buf[0], 42);
    }

    #[test]
    fn test_object_constructor_and_method_scaffolding() {
        let mut status = RustCallStatus::default();
        let handle = uniffi_uniffi_regression_macro_hygiene_fn_constructor_hygieneobject_new(
            1,
            2,
            3,
            4,
            5,
            6,
            &mut status,
        );
        assert_eq!(status.code, RustCallStatusCode::Success);

        let cloned = unsafe { handle.clone_arc_handle::<HygieneObject>() };
        let mut status = RustCallStatus::default();
        let ret = uniffi_uniffi_regression_macro_hygiene_fn_method_hygieneobject_sync_method(
            cloned,
            10,
            20,
            30,
            40,
            50,
            60,
            &mut status,
        );
        assert_eq!(status.code, RustCallStatusCode::Success);
        assert_eq!(ret, 21 + 210);

        let _ = unsafe { handle.into_arc::<HygieneObject>() };
    }

    #[test]
    fn test_foreign_sync_trait_vtable() {
        static VTABLE: UniFfiTraitVtableForeignSyncTrait = UniFfiTraitVtableForeignSyncTrait {
            uniffi_free: noop_free,
            uniffi_clone: noop_clone,
            callback_locals: sum_three_args,
            vtable_params: sum_three_args,
            scaffolding_params: sum_four_args,
            arc_receiver: sum_four_args,
        };
        uniffi_uniffi_regression_macro_hygiene_fn_init_callback_vtable_foreignsynctrait(
            NonNull::from(&VTABLE),
        );

        let proxy =
            <Arc<dyn ForeignSyncTrait> as Lift<UniFfiTag>>::try_lift(Handle::from_raw_unchecked(1))
                .unwrap();
        assert_eq!(proxy.callback_locals(1, 2, 4), 7);
        assert_eq!(proxy.vtable_params(8, 16, 32), 56);
    }

    #[test]
    fn test_sync_callback_interface_vtable() {
        static VTABLE: UniFfiTraitVtableSyncCallback = UniFfiTraitVtableSyncCallback {
            uniffi_free: noop_free,
            uniffi_clone: noop_clone,
            callback_locals: sum_three_args,
            vtable_params: sum_three_args,
        };
        uniffi_uniffi_regression_macro_hygiene_fn_init_callback_vtable_synccallback(NonNull::from(
            &VTABLE,
        ));

        let proxy = <Box<dyn SyncCallback> as Lift<UniFfiTag>>::try_lift(1).unwrap();
        assert_eq!(proxy.callback_locals(10, 20, 40), 70);
        assert_eq!(proxy.vtable_params(1, 2, 4), 7);
    }
}
