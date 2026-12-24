/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

mod submodule {
    #[uniffi::export(name = "renamed_function")]
    pub fn function(record: Record) -> Enum {
        Enum::Record(record)
    }

    #[derive(Debug, uniffi::Record)]
    #[uniffi(name = "RenamedRecord")]
    #[uniffi::export(Debug, name = "RenamedRecord")]
    pub struct Record {
        #[uniffi(name = "renamed_field")]
        item: i32,
    }

    #[derive(Debug, uniffi::Enum)]
    #[uniffi::export(Debug, name = "RenamedEnum")]
    #[uniffi(name = "RenamedEnum")]
    pub enum Enum {
        #[uniffi(name = "RenamedVariant")]
        VariantA,
        Record(Record),
    }

    #[derive(uniffi::Enum)]
    #[uniffi(name = "RenamedEnumWithFields")]
    pub enum EnumWithFields {
        #[uniffi(name = "RenamedVariantWithFields")]
        VariantWithFields {
            #[uniffi(name = "renamed_variant_field")]
            field: u32,
        },
    }

    #[derive(thiserror::Error, uniffi::Error, Debug)]
    #[uniffi(name = "RenamedError")]
    pub enum MyError {
        #[error("Simple error")]
        #[uniffi(name = "RenamedErrorVariant")]
        Simple,
    }

    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, uniffi::Object)]
    #[uniffi::export(Debug, Display, Eq, Ord, Hash, name = "RenamedObject")]
    #[uniffi(name = "RenamedObject")]
    pub struct Object {
        value: i32,
    }

    impl std::fmt::Display for Object {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "Object({})", self.value)
        }
    }

    #[uniffi::export(name = "RenamedObject")]
    impl Object {
        // The primary constructor is excluded by the toml configuration
        #[uniffi::constructor]
        pub fn new(value: i32) -> Self {
            Object { value }
        }

        #[uniffi::constructor(name = "renamed_constructor")]
        pub fn new_secondary(value: i32) -> Self {
            Object { value }
        }

        #[uniffi::method(name = "renamed_method")]
        pub fn method(&self) -> i32 {
            self.value
        }

        pub fn method_to_exclude(&self) {}
    }

    // Can't rename traits yet, should be possible though, just trickier.
    #[uniffi::export]
    pub trait Trait: Send + Sync {
        #[uniffi::method(name = "renamed_trait_method")]
        fn trait_method(&self, value: i32) -> i32;
    }

    struct TraitImpl {
        multiplier: i32,
    }

    impl Trait for TraitImpl {
        fn trait_method(&self, value: i32) -> i32 {
            value * self.multiplier
        }
    }

    #[uniffi::export(name = "create_trait_impl")]
    pub fn create_trait_impl(multiplier: i32) -> std::sync::Arc<dyn Trait> {
        std::sync::Arc::new(TraitImpl { multiplier })
    }

    /// BINDINGS TESTS
    ///
    /// The way our tests are setup makes it inconvenient to reuse the above,
    /// so we duplicate much of the above for testing renaming tests in bindings.
    ///
    /// All types have a "bindings" prefix, the actual bindings will replace with, eg, "python"
    #[uniffi::export]
    pub fn binding_function(record: Option<BindingRecord>) -> Result<BindingEnum, BindingError> {
        match record {
            Some(r) => Ok(BindingEnum::Record(r)),
            None => Err(BindingError::Simple),
        }
    }

    #[derive(uniffi::Record)]
    pub struct BindingRecord {
        item: i32,
    }

    #[derive(uniffi::Record)]
    pub struct RecordToExclude {
        field: bool,
    }

    #[derive(uniffi::Enum)]
    pub enum BindingEnum {
        VariantA,
        Record(BindingRecord),
    }

    #[derive(uniffi::Enum)]
    pub enum BindingEnumWithFields {
        VariantA {
            binding_int: u32,
        },
        Record {
            binding_record: BindingRecord,
            binding_int: u32,
        },
    }

    #[derive(thiserror::Error, uniffi::Error, Debug)]
    pub enum BindingError {
        #[error("Simple error")]
        Simple,
    }

    #[derive(uniffi::Object)]
    pub struct BindingObject {
        value: i32,
    }

    #[uniffi::export]
    impl BindingObject {
        #[uniffi::constructor]
        pub fn new(value: i32) -> Self {
            BindingObject { value }
        }

        pub fn method(&self, arg: i32) -> Result<i32, BindingError> {
            Ok(self.value + arg)
        }
    }

    #[uniffi::export]
    pub trait BindingTrait: Send + Sync {
        fn trait_method(&self, value: i32) -> i32;
    }

    struct BindingTraitImpl {
        multiplier: i32,
    }

    impl BindingTrait for BindingTraitImpl {
        fn trait_method(&self, value: i32) -> i32 {
            value * self.multiplier
        }
    }

    #[uniffi::export]
    pub fn create_binding_trait_impl(multiplier: i32) -> std::sync::Arc<dyn BindingTrait> {
        std::sync::Arc::new(BindingTraitImpl { multiplier })
    }

    /// A callback interface (foreign-only trait), renamed via TOML (#2381).
    #[uniffi::export(callback_interface)]
    pub trait BindingCallback: Send + Sync {
        fn callback_method(&self, value: i32) -> i32;
    }

    #[uniffi::export]
    pub fn call_binding_callback(callback: Box<dyn BindingCallback>, value: i32) -> i32 {
        callback.callback_method(value)
    }

    #[uniffi::export]
    pub fn function_to_exclude() {}

    // Used to renaming a custom type that also has binding configuration
    pub use url::Url;
    uniffi::custom_type!(Url, String, {
        remote,
        lower: |url| url.to_string(),
        try_lift: |raw_url| Ok(Url::parse(&raw_url)?),
    });

    #[uniffi::export]
    pub fn roundtrip_url(url: Url) -> Url {
        url
    }
}

pub use submodule::*;

uniffi::setup_scaffolding!();
