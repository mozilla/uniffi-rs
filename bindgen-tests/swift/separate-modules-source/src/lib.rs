/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! The types that `uniffi-fixture-swift-separate-modules` uses as external types.
//!
//! Their Swift bindings are compiled into a module of their own, `SeparateModulesSource`, which the
//! other crate's bindings import.

use std::sync::Arc;

uniffi::setup_scaffolding!("swift_separate_modules_source");

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct SourceRecord {
    pub name: String,
    pub kind: SourceEnum,
}

#[derive(uniffi::Enum, Debug, Clone, PartialEq)]
pub enum SourceEnum {
    One,
    Two,
}

#[derive(uniffi::Enum, Debug, Clone, PartialEq)]
pub enum SourceEnumWithData {
    Empty,
    Value { value: u32 },
}

#[derive(uniffi::Error, thiserror::Error, Debug)]
pub enum SourceError {
    #[error("Oops")]
    Oops,
    #[error("Message({message})")]
    Message { message: String },
}

#[derive(uniffi::Object)]
pub struct SourceInterface {
    value: u32,
}

#[uniffi::export]
impl SourceInterface {
    #[uniffi::constructor]
    pub fn new(value: u32) -> Arc<Self> {
        Arc::new(Self { value })
    }

    pub fn get_value(&self) -> u32 {
        self.value
    }
}

/// A trait the foreign side can implement, so that the other crate's bindings must initialize
/// this crate's callback vtable before passing an implementation in.
#[uniffi::export(with_foreign)]
pub trait SourceTrait: Send + Sync {
    fn name(&self) -> String;
}

pub struct SourceCustomType(pub u64);

uniffi::custom_type!(SourceCustomType, u64, {
    try_lift: |val| Ok(SourceCustomType(val)),
    lower: |custom| custom.0,
});
