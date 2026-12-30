/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

pub fn def(class: u32) -> u32 {
    class
}

pub struct KeywordObject;

impl KeywordObject {
    fn new() -> Self {
        Self
    }

    pub fn begin(&self, def: u32) -> u32 {
        def
    }
}

pub struct KeywordRecord {
    end: u32,
}

pub fn roundtrip_record(value: KeywordRecord) -> KeywordRecord {
    value
}

#[allow(non_camel_case_types)]
pub enum KeywordEnum {
    class,
    def,
}

pub fn roundtrip_enum(value: KeywordEnum) -> KeywordEnum {
    value
}

#[allow(non_camel_case_types)]
#[derive(Debug, thiserror::Error)]
pub enum KeywordError {
    #[error("keyword error")]
    begin { class: u32 },
}

pub fn fail_with_keyword() -> Result<(), KeywordError> {
    Err(KeywordError::begin { class: 42 })
}

// Export the async callback methods with proc macros because UDL callback
// scaffolding emits synchronous Rust methods.
#[uniffi::export(callback_interface)]
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait KeywordCallback: Send + Sync {
    fn next(&self, start: u32, end: u32) -> Vec<u32>;
    async fn r#yield(&self, start: u32, end: u32) -> Vec<u32>;
}

#[uniffi::export(with_foreign)]
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait KeywordTrait: Send + Sync {
    fn next(&self, start: u32, end: u32) -> Vec<u32>;
    async fn r#yield(&self, start: u32, end: u32) -> Vec<u32>;
}

#[uniffi::export]
pub fn call_callback(callback: Box<dyn KeywordCallback>) -> Vec<u32> {
    callback.next(1, 2)
}

#[uniffi::export]
pub async fn call_async_callback(callback: Box<dyn KeywordCallback>) -> Vec<u32> {
    callback.r#yield(3, 4).await
}

#[uniffi::export]
pub fn call_trait(callback: Arc<dyn KeywordTrait>) -> Vec<u32> {
    callback.next(5, 6)
}

#[uniffi::export]
pub async fn call_async_trait(callback: Arc<dyn KeywordTrait>) -> Vec<u32> {
    callback.r#yield(7, 8).await
}

uniffi::include_scaffolding!("keywords");
