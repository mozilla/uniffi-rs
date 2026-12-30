/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

// Create 2 custom types on the Rust side.
//
// Bindings tests will typically customize only one of them on the foreign side.
pub struct CustomType1(u64);
pub struct CustomType2(u64);

uniffi::custom_type!(CustomType1, u64, {
    try_lift: |val| {
        if val > 1000 {
            Err(CustomTypeError::Overflow.into())
        } else {
            Ok(CustomType1(val))
        }
    },
    lower: |custom| custom.0,
});
uniffi::custom_type!(CustomType2, u64, {
    try_lift: |val| Ok(CustomType2(val)),
    lower: |custom| custom.0,
});

/// Custom type that lowers another user-defined type
#[derive(uniffi::Object)]
pub struct CustomTypeInterface {
    value: u64,
}

#[uniffi::export]
impl CustomTypeInterface {
    #[uniffi::constructor]
    pub fn new(value: u64) -> Arc<Self> {
        Arc::new(Self { value })
    }

    pub fn get_value(&self) -> u64 {
        self.value
    }
}

pub struct CustomType3(u64);

uniffi::custom_type!(CustomType3, Arc<CustomTypeInterface>, {
    try_lift: |int| Ok(CustomType3(int.value)),
    lower: |custom| CustomTypeInterface::new(custom.0),
});

// Custom types that wrap signed ints.
//
// Kotlin uses `Int` for the first 2, one by default and one with a config, and a class from another
// package for the third.
pub struct CustomType4(i32);
pub struct CustomType5(i64);
pub struct CustomType6(i64);

uniffi::custom_type!(CustomType4, i32, {
    try_lift: |val| Ok(CustomType4(val)),
    lower: |custom| custom.0,
});
uniffi::custom_type!(CustomType5, i64, {
    try_lift: |val| Ok(CustomType5(val)),
    lower: |custom| custom.0,
});
uniffi::custom_type!(CustomType6, i64, {
    try_lift: |val| Ok(CustomType6(val)),
    lower: |custom| custom.0,
});

#[uniffi::export]
pub fn roundtrip_custom_type1(custom1: CustomType1) -> CustomType1 {
    custom1
}

#[uniffi::export]
pub fn roundtrip_custom_type2(custom2: CustomType2) -> CustomType2 {
    custom2
}

#[uniffi::export]
pub fn roundtrip_custom_type3(custom3: CustomType3) -> CustomType3 {
    custom3
}

#[uniffi::export]
pub fn roundtrip_custom_type1_opt(custom1: Option<CustomType1>) -> Option<CustomType1> {
    custom1
}

#[uniffi::export]
pub fn roundtrip_custom_type2_opt(custom2: Option<CustomType2>) -> Option<CustomType2> {
    custom2
}

#[uniffi::export]
pub fn roundtrip_custom_type3_opt(custom3: Option<CustomType3>) -> Option<CustomType3> {
    custom3
}

#[uniffi::export]
pub fn roundtrip_custom_type4_opt(custom4: Option<CustomType4>) -> Option<CustomType4> {
    custom4
}

#[uniffi::export]
pub fn roundtrip_custom_type5_opt(custom5: Option<CustomType5>) -> Option<CustomType5> {
    custom5
}

#[uniffi::export]
pub fn roundtrip_custom_type6_opt(custom6: Option<CustomType6>) -> Option<CustomType6> {
    custom6
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CustomTypeError {
    #[error("Overflow")]
    Overflow,
}

#[uniffi::export]
pub fn try_roundtrip_custom_type1(custom1: CustomType1) -> Result<CustomType1, CustomTypeError> {
    Ok(custom1)
}
