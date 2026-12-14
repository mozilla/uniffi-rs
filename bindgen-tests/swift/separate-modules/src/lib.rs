/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::sync::Arc;

use uniffi_swift_separate_modules_source::{
    SourceCustomType, SourceEnum, SourceEnumWithData, SourceError, SourceInterface, SourceRecord,
    SourceTrait,
};

uniffi::setup_scaffolding!("swift_separate_modules");

/// A local record with external types as fields.
#[derive(uniffi::Record)]
pub struct ConsumerRecord {
    pub record: SourceRecord,
    pub maybe_enum: Option<SourceEnum>,
    pub records: Vec<SourceRecord>,
    pub by_name: HashMap<String, SourceEnumWithData>,
    pub custom: SourceCustomType,
}

#[uniffi::export]
pub fn roundtrip_source_record(rec: SourceRecord) -> SourceRecord {
    rec
}

#[uniffi::export]
pub fn roundtrip_source_enum(en: SourceEnum) -> SourceEnum {
    en
}

#[uniffi::export]
pub fn roundtrip_source_enum_with_data(en: SourceEnumWithData) -> SourceEnumWithData {
    en
}

#[uniffi::export]
pub fn roundtrip_source_interface(interface: Arc<SourceInterface>) -> Arc<SourceInterface> {
    interface
}

#[uniffi::export]
pub fn roundtrip_source_custom_type(custom: SourceCustomType) -> SourceCustomType {
    custom
}

#[uniffi::export]
pub fn roundtrip_consumer_record(rec: ConsumerRecord) -> ConsumerRecord {
    rec
}

#[uniffi::export]
pub fn fail_with_source_error(message: Option<String>) -> Result<(), SourceError> {
    match message {
        Some(message) => Err(SourceError::Message { message }),
        None => Err(SourceError::Oops),
    }
}

#[uniffi::export]
pub fn call_source_trait(t: Arc<dyn SourceTrait>) -> String {
    t.name()
}
