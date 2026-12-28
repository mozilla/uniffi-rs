/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Trait interface test.  This is the like the `callback_interfaces` module, except it uses a
//! trait that has `with_foreign` enabled (AKA a trait interface).  This means UniFFI supports both
//! Rust and foreign language implementations of the trait.  Also includes a minimal
//! `#[uniffi::export(foreign)]` trait to verify the foreign-only codegen path.

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

use crate::errors::TestError;
use crate::{
    callback_interfaces::CallbackInterfaceNumbers, enums::EnumWithData, interfaces::TestInterface,
    records::SimpleRec,
};

/// Trait interface that can be implemented by both Rust and the foreign side
///
/// This is the main thing we'll test
#[uniffi::export(rust, foreign)]
pub trait TestTraitInterface: Send + Sync {
    /// No-op function, this tests if that we can make calls at all
    fn noop(&self);
    /// Get the internal value
    fn get_value(&self) -> u32;
    /// Set the internal value
    ///
    /// Also, input an Arc to test that code path
    fn set_value(self: Arc<Self>, value: u32);

    // Test inputting/outputting different types
    fn roundtrip_record(&self, value: SimpleRec) -> SimpleRec;
    fn roundtrip_enum(&self, value: EnumWithData) -> EnumWithData;
    fn roundtrip_interface(&self, value: Arc<TestInterface>) -> Arc<TestInterface>;

    /// Method aimed at maximizing the complexity
    ///
    /// This inputs a bunch of different types and also can throw an error
    ///
    /// This should return an error if `numbers.a == numbers.b` otherwise it should return numbers back
    /// unchanged.
    fn throw_if_equal(
        &self,
        numbers: CallbackInterfaceNumbers,
    ) -> Result<CallbackInterfaceNumbers, TestError>;
}

impl dyn TestTraitInterface {
    // Inherent method with the same name as the trait method name.
    //
    // UniFFI should use a fully-qualified function syntax to ensure the trait method is called.
    #[allow(unused)]
    fn get_value(&self) -> u32 {
        10000
    }
}

#[uniffi::export]
pub fn invoke_test_trait_interface_noop(interface: Arc<dyn TestTraitInterface>) {
    interface.noop()
}

#[uniffi::export]
pub fn invoke_test_trait_interface_get_value(interface: Arc<dyn TestTraitInterface>) -> u32 {
    <dyn TestTraitInterface as TestTraitInterface>::get_value(interface.as_ref())
}

#[uniffi::export]
pub fn invoke_test_trait_interface_set_value(interface: Arc<dyn TestTraitInterface>, value: u32) {
    interface.set_value(value)
}

#[uniffi::export]
pub fn invoke_test_trait_interface_roundtrip_record(
    interface: Arc<dyn TestTraitInterface>,
    rec: SimpleRec,
) -> SimpleRec {
    interface.roundtrip_record(rec)
}

#[uniffi::export]
pub fn invoke_test_trait_interface_roundtrip_enum(
    interface: Arc<dyn TestTraitInterface>,
    en: EnumWithData,
) -> EnumWithData {
    interface.roundtrip_enum(en)
}

#[uniffi::export]
pub fn invoke_test_trait_interface_roundtrip_interface(
    interface: Arc<dyn TestTraitInterface>,
    iface: Arc<TestInterface>,
) -> Arc<TestInterface> {
    interface.roundtrip_interface(iface)
}

#[uniffi::export]
pub fn invoke_test_trait_interface_throw_if_equal(
    interface: Arc<dyn TestTraitInterface>,
    numbers: CallbackInterfaceNumbers,
) -> Result<CallbackInterfaceNumbers, TestError> {
    interface.throw_if_equal(numbers)
}

/// Create an implementation of the interface in Rust
#[uniffi::export]
pub fn create_test_trait_interface(value: u32) -> Arc<dyn TestTraitInterface> {
    Arc::new(TestTraitInterfaceImpl {
        value: AtomicU32::new(value),
    })
}

pub struct TestTraitInterfaceImpl {
    value: AtomicU32,
}

impl TestTraitInterface for TestTraitInterfaceImpl {
    fn noop(&self) {}

    fn get_value(&self) -> u32 {
        self.value.load(Ordering::Relaxed)
    }

    fn set_value(self: Arc<Self>, value: u32) {
        self.value.store(value, Ordering::Relaxed);
    }

    fn roundtrip_record(&self, value: SimpleRec) -> SimpleRec {
        value
    }

    fn roundtrip_enum(&self, value: EnumWithData) -> EnumWithData {
        value
    }

    fn roundtrip_interface(&self, value: Arc<TestInterface>) -> Arc<TestInterface> {
        value
    }

    fn throw_if_equal(
        &self,
        numbers: CallbackInterfaceNumbers,
    ) -> Result<CallbackInterfaceNumbers, TestError> {
        if numbers.a == numbers.b {
            Err(TestError::Failure1)
        } else {
            Ok(numbers)
        }
    }
}

/// Async version of `TestTraitInterface`
#[uniffi::export(with_foreign)]
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait AsyncTestTraitInterface: Send + Sync {
    /// No-op function, this tests if that we can make calls at all
    async fn noop(&self);
    /// Get the internal value
    async fn get_value(&self) -> u32;
    /// Set the internal value
    async fn set_value(&self, value: u32);
    /// Method aimed at maximizing the complexity
    ///
    /// This should return an error if `numbers.a == numbers.b` otherwise it should return numbers back
    /// unchanged.
    async fn throw_if_equal(
        &self,
        numbers: CallbackInterfaceNumbers,
    ) -> Result<CallbackInterfaceNumbers, TestError>;
}

#[uniffi::export]
pub fn create_async_test_trait_interface(value: u32) -> Arc<dyn AsyncTestTraitInterface> {
    Arc::new(TestTraitInterfaceImpl {
        value: AtomicU32::new(value),
    })
}

#[uniffi::export]
pub async fn invoke_async_test_trait_interface_noop(interface: Arc<dyn AsyncTestTraitInterface>) {
    interface.noop().await
}

#[uniffi::export]
pub async fn invoke_async_test_trait_interface_get_value(
    interface: Arc<dyn AsyncTestTraitInterface>,
) -> u32 {
    interface.get_value().await
}

#[uniffi::export]
pub async fn invoke_async_test_trait_interface_set_value(
    interface: Arc<dyn AsyncTestTraitInterface>,
    value: u32,
) {
    interface.set_value(value).await
}

#[uniffi::export]
pub async fn invoke_async_test_trait_interface_throw_if_equal(
    interface: Arc<dyn AsyncTestTraitInterface>,
    numbers: CallbackInterfaceNumbers,
) -> Result<CallbackInterfaceNumbers, TestError> {
    interface.throw_if_equal(numbers).await
}

#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
impl AsyncTestTraitInterface for TestTraitInterfaceImpl {
    async fn noop(&self) {}

    async fn get_value(&self) -> u32 {
        self.value.load(Ordering::Relaxed)
    }

    async fn set_value(&self, value: u32) {
        self.value.store(value, Ordering::Relaxed);
    }

    async fn throw_if_equal(
        &self,
        numbers: CallbackInterfaceNumbers,
    ) -> Result<CallbackInterfaceNumbers, TestError> {
        if numbers.a == numbers.b {
            Err(TestError::Failure1)
        } else {
            Ok(numbers)
        }
    }
}

/// Async trait interface with methods that input/output other trait interfaces
#[uniffi::export(with_foreign)]
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait AsyncTestTraitInterfaceProvider: Send + Sync {
    async fn roundtrip_trait_interface(
        &self,
        interface: Arc<dyn TestTraitInterface>,
    ) -> Arc<dyn TestTraitInterface>;
    /// This should return an error if `value == 0` otherwise it should return a new trait interface
    async fn create_or_throw(&self, value: u32) -> Result<Arc<dyn TestTraitInterface>, TestError>;
}

#[uniffi::export]
pub async fn invoke_async_test_trait_interface_provider_roundtrip_trait_interface(
    provider: Arc<dyn AsyncTestTraitInterfaceProvider>,
    interface: Arc<dyn TestTraitInterface>,
) -> Arc<dyn TestTraitInterface> {
    provider.roundtrip_trait_interface(interface).await
}

#[uniffi::export]
pub async fn invoke_async_test_trait_interface_provider_create_or_throw(
    provider: Arc<dyn AsyncTestTraitInterfaceProvider>,
    value: u32,
) -> Result<Arc<dyn TestTraitInterface>, TestError> {
    provider.create_or_throw(value).await
}

/// Rust-only trait interface: no foreign impl.
/// A single method is enough to smoke-test the foreign-only codegen path.
#[uniffi::export(rust)]
pub trait TestRustOnlyTraitInterface: Send + Sync {
    fn throw_if_equal(
        &self,
        numbers: CallbackInterfaceNumbers,
    ) -> Result<CallbackInterfaceNumbers, TestError>;
}

/// Create an implementation of the interface in Rust
#[uniffi::export]
pub fn create_rust_only_test_trait_interface() -> Arc<dyn TestRustOnlyTraitInterface> {
    Arc::new(TestRustOnlyTraitInterfaceImpl)
}

pub struct TestRustOnlyTraitInterfaceImpl;

impl TestRustOnlyTraitInterface for TestRustOnlyTraitInterfaceImpl {
    fn throw_if_equal(
        &self,
        numbers: CallbackInterfaceNumbers,
    ) -> Result<CallbackInterfaceNumbers, TestError> {
        if numbers.a == numbers.b {
            Err(TestError::Failure1)
        } else {
            Ok(numbers)
        }
    }
}

/// Foreign-only trait interface: no Rust impl, no `create_*` export.
/// A single method is enough to smoke-test the foreign-only codegen path.
#[uniffi::export(foreign)]
pub trait TestForeignOnlyTraitInterface: Send + Sync {
    fn throw_if_equal(
        &self,
        numbers: CallbackInterfaceNumbers,
    ) -> Result<CallbackInterfaceNumbers, TestError>;
}

#[uniffi::export]
pub fn invoke_test_foreign_only_trait_throw_if_equal(
    interface: Arc<dyn TestForeignOnlyTraitInterface>,
    numbers: CallbackInterfaceNumbers,
) -> Result<CallbackInterfaceNumbers, TestError> {
    interface.throw_if_equal(numbers)
}

#[uniffi::export]
pub fn invoke_foreign_trait_on_rust_thread(
    interface: Arc<dyn TestForeignOnlyTraitInterface>,
    numbers: CallbackInterfaceNumbers,
) -> Result<CallbackInterfaceNumbers, TestError> {
    std::thread::spawn(move || interface.throw_if_equal(numbers))
        .join()
        .unwrap()
}

#[uniffi::export]
pub fn roundtrip_test_foreign_only_trait(
    interface: Arc<dyn TestForeignOnlyTraitInterface>,
) -> Arc<dyn TestForeignOnlyTraitInterface> {
    interface
}

// Functions to round-trip trait interfaces across the FFI
//
// These are used to test that they still work after being lifted/lowered.
// The list versions are there to test them being passed via a `RustBuffer`.

#[uniffi::export]
pub fn roundtrip_test_trait_interface(
    interface: Arc<dyn TestTraitInterface>,
) -> Arc<dyn TestTraitInterface> {
    interface
}

#[uniffi::export]
pub fn roundtrip_test_trait_interface_list(
    interfaces: Vec<Arc<dyn TestTraitInterface>>,
) -> Vec<Arc<dyn TestTraitInterface>> {
    interfaces
}

#[uniffi::export]
pub fn roundtrip_async_test_trait_interface(
    interface: Arc<dyn AsyncTestTraitInterface>,
) -> Arc<dyn AsyncTestTraitInterface> {
    interface
}

#[uniffi::export]
pub fn roundtrip_async_test_trait_interface_list(
    interfaces: Vec<Arc<dyn AsyncTestTraitInterface>>,
) -> Vec<Arc<dyn AsyncTestTraitInterface>> {
    interfaces
}

#[uniffi::export]
pub fn roundtrip_optional_test_trait_interface(
    interface: Option<Arc<dyn TestTraitInterface>>,
) -> Option<Arc<dyn TestTraitInterface>> {
    interface
}

/// Trait interface with a `Debug` supertrait.
///
/// The struct that UniFFI generates for foreign implementations must implement `Debug` as well.
#[uniffi::export(with_foreign)]
pub trait TestDebugTraitInterface: Send + Sync + std::fmt::Debug {
    fn get_value(&self) -> u32;
}

#[uniffi::export]
pub fn invoke_test_debug_trait_interface_get_value(
    interface: Arc<dyn TestDebugTraitInterface>,
) -> u32 {
    interface.get_value()
}

/// Format a `TestDebugTraitInterface` using its `Debug` impl and check that it's non-empty.
#[uniffi::export]
pub fn test_debug_trait_interface_has_debug_output(
    interface: Arc<dyn TestDebugTraitInterface>,
) -> bool {
    !format!("{interface:?}").is_empty()
}
