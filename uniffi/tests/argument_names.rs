/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Test that functions can be exported when an argument has the same name as the function

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn size(size: u32) -> u32 {
    size
}

#[uniffi::export]
pub async fn delay(delay: u32) -> u32 {
    delay
}

#[uniffi::export]
pub fn name(name: &str) -> String {
    name.to_string()
}

#[uniffi::export]
pub fn r#type(r#type: u32) -> u32 {
    r#type
}

#[uniffi::export]
pub fn ignored(_ignored: u32) {}

#[test]
fn test_argument_named_like_function() {
    let mut call_status = uniffi::RustCallStatus::default();
    let result = uniffi_uniffi_fn_func_size(3, &mut call_status);
    assert_eq!(call_status.code, uniffi::RustCallStatusCode::Success);
    assert_eq!(result, 3);
}
