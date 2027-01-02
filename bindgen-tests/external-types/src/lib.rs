/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

uniffi::setup_scaffolding!("uniffi_bindgen_tests_external_types_source");

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct ExternalRec {
    pub a: u8,
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalEnum {
    One,
    Two,
    Three,
}

#[derive(uniffi::Object)]
pub struct ExternalInterface {
    value: u32,
}

#[uniffi::export]
impl ExternalInterface {
    #[uniffi::constructor]
    pub fn new(value: u32) -> Self {
        Self { value }
    }

    pub fn get_value(&self) -> u32 {
        self.value
    }
}

pub struct ExternalCustomType(u64);

uniffi::custom_type!(ExternalCustomType, u64, {
    try_lift: |val| Ok(ExternalCustomType(val)),
    lower: |custom| custom.0,
});

pub struct ExternalUrl(String);

uniffi::custom_type!(ExternalUrl, String, {
    try_lift: |val| Ok(ExternalUrl(val)),
    lower: |custom| custom.0,
});

/// Nested fields of this record are also defined in this crate. Serializing it
/// from a consumer still has to call this crate's readers/writers for `en`/`rec`.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct ExternalNestedRec {
    pub en: ExternalEnum,
    pub rec: ExternalRec,
}

pub struct NestedExternalRec(pub ExternalRec);

uniffi::custom_newtype!(NestedExternalRec, ExternalRec);

pub struct NestedExternalInterface(pub Arc<ExternalInterface>);

uniffi::custom_newtype!(NestedExternalInterface, Arc<ExternalInterface>);

/// Like `NestedExternalRec`, but with more fields
pub struct WrappedExternalNestedRec(pub ExternalNestedRec);

uniffi::custom_newtype!(WrappedExternalNestedRec, ExternalNestedRec);

#[derive(uniffi::Error, thiserror::Error, Debug)]
pub enum ExternalError {
    #[error("Boom")]
    Boom,
}

/// Not a UniFFI type, `uniffi-bindgen-tests` declares a remote type for it
#[derive(thiserror::Error, Debug)]
pub enum RemoteError {
    #[error("Unexpected: {reason}")]
    Unexpected { reason: String },
}

// The orphan rule only allows this impl in the crate that defines the error
impl From<uniffi::UnexpectedUniFFICallbackError> for RemoteError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Unexpected { reason: e.reason }
    }
}

// Most of our functions that use external types are in `bindgen-tests`.
// Add a couple here to make sure bindings can handle functions
// in both crates inputing/returning the external types.

#[uniffi::export]
pub fn roundtrip_ext_record_from_ext_types(rec: ExternalRec) -> ExternalRec {
    rec
}

#[uniffi::export]
pub fn roundtrip_ext_nested_rec_from_ext_types(rec: ExternalNestedRec) -> ExternalNestedRec {
    rec
}

// `uniffi-bindgen-tests` also uses `Vec<ExternalEnum>`.
// Make sure bindings can handle both crates using the same composite type.
#[uniffi::export]
pub fn roundtrip_ext_enums_from_ext_types(ens: Vec<ExternalEnum>) -> Vec<ExternalEnum> {
    ens
}
