/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Callables with a large number of arguments, counting the fields of the records.
//!
//! Bindings that pass each field as a separate FFI argument may need to special-case these.
//! Each callable returns its arguments as the fields of a `NestedLargeRec`.

use crate::records::{create_large_rec, LargeRec, NestedLargeRec};

#[derive(uniffi::Object, Default)]
pub struct LargeArgsTestInterface;

// Create the arguments for the callables, each field has different values
#[uniffi::export]
pub fn create_large_args() -> NestedLargeRec {
    let large_rec = |n: u8| {
        let mut rec = create_large_rec();
        rec.a.field_u8 = n;
        rec
    };
    NestedLargeRec {
        a: large_rec(1),
        b: large_rec(2),
        c: large_rec(3),
        d: large_rec(4),
        e: large_rec(5),
        f: large_rec(6),
    }
}

#[uniffi::export]
pub fn large_args(
    a: LargeRec,
    b: LargeRec,
    c: LargeRec,
    d: LargeRec,
    e: LargeRec,
    f: LargeRec,
) -> NestedLargeRec {
    NestedLargeRec { a, b, c, d, e, f }
}

// The last argument is passed by reference.
// Bindings may need to pass it differently than the ones before it.
#[uniffi::export]
pub fn large_args_with_ref(
    a: LargeRec,
    b: LargeRec,
    c: LargeRec,
    d: LargeRec,
    e: LargeRec,
    f: LargeRec,
    interface: &LargeArgsTestInterface,
) -> NestedLargeRec {
    interface.large_args(a, b, c, d, e, f)
}

#[uniffi::export]
pub async fn async_large_args(
    a: LargeRec,
    b: LargeRec,
    c: LargeRec,
    d: LargeRec,
    e: LargeRec,
    f: LargeRec,
) -> NestedLargeRec {
    NestedLargeRec { a, b, c, d, e, f }
}

#[uniffi::export]
impl LargeRec {
    // The receiver is returned as the first field
    pub fn large_args(
        &self,
        b: LargeRec,
        c: LargeRec,
        d: LargeRec,
        e: LargeRec,
        f: LargeRec,
    ) -> NestedLargeRec {
        NestedLargeRec {
            a: self.clone(),
            b,
            c,
            d,
            e,
            f,
        }
    }
}

#[uniffi::export]
impl LargeArgsTestInterface {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn large_args(
        &self,
        a: LargeRec,
        b: LargeRec,
        c: LargeRec,
        d: LargeRec,
        e: LargeRec,
        f: LargeRec,
    ) -> NestedLargeRec {
        NestedLargeRec { a, b, c, d, e, f }
    }
}

#[uniffi::export(callback_interface)]
pub trait TestLargeArgsCallbackInterface {
    fn large_args(
        &self,
        a: LargeRec,
        b: LargeRec,
        c: LargeRec,
        d: LargeRec,
        e: LargeRec,
        f: LargeRec,
    ) -> NestedLargeRec;
}

#[uniffi::export]
pub fn invoke_test_large_args_callback_interface(
    cbi: Box<dyn TestLargeArgsCallbackInterface>,
    a: LargeRec,
    b: LargeRec,
    c: LargeRec,
    d: LargeRec,
    e: LargeRec,
    f: LargeRec,
) -> NestedLargeRec {
    cbi.large_args(a, b, c, d, e, f)
}

#[uniffi::export(callback_interface)]
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait TestAsyncLargeArgsCallbackInterface: Send + Sync {
    async fn large_args(
        &self,
        a: LargeRec,
        b: LargeRec,
        c: LargeRec,
        d: LargeRec,
        e: LargeRec,
        f: LargeRec,
    ) -> NestedLargeRec;
}

#[uniffi::export]
pub async fn invoke_test_async_large_args_callback_interface(
    cbi: Box<dyn TestAsyncLargeArgsCallbackInterface>,
    a: LargeRec,
    b: LargeRec,
    c: LargeRec,
    d: LargeRec,
    e: LargeRec,
    f: LargeRec,
) -> NestedLargeRec {
    cbi.large_args(a, b, c, d, e, f).await
}
