/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::io;

/// Error enum
#[derive(uniffi::Error, thiserror::Error, Debug)]
pub enum TestError {
    #[error("Failure1")]
    Failure1,
    #[error("Failure2(data={data})")]
    Failure2 { data: String },
    #[error("Failure3(code={0})")]
    Failure3(u32),
    #[error("Failure4(message={message})")]
    Failure4 { message: String },
}

/// Flat error enum
///
/// The associated data for this won't be across the FFI.  Flat errors are mostly just a historical
/// artifact, but there are some use-cases for them -- for example variants that wrap errors from
/// other crates.
#[derive(uniffi::Error, thiserror::Error, Debug)]
#[uniffi(flat_error)]
pub enum TestFlatError {
    /// Here's an example of a variant that only works with a flat error, `io::Error` is not
    /// UniFFI compatible and can't be passed across the FFI.
    #[error("Failure1")]
    IoError(io::Error),
}

/// Error enum with no data.
///
/// This is subtly different than a flat error
#[derive(uniffi::Error, thiserror::Error, Debug)]
pub enum TestErrorNoData {
    #[error("Failure1")]
    Failure1,
    #[error("Failure2")]
    Failure2,
    #[error("Failure3")]
    Failure3,
}

#[uniffi::export]
pub fn func_with_error(input: u32) -> Result<(), TestError> {
    match input {
        0 => Err(TestError::Failure1),
        1 => Err(TestError::Failure2 {
            data: "DATA".to_string(),
        }),
        2 => Err(TestError::Failure4 {
            message: "MESSAGE".to_string(),
        }),
        n if n < 100 => Err(TestError::Failure3(n)),
        _ => Ok(()),
    }
}

#[uniffi::export]
pub fn func_with_flat_error(input: u32) -> Result<(), TestFlatError> {
    match input {
        0 => Err(TestFlatError::IoError(io::Error::new(
            io::ErrorKind::NotFound,
            "NotFound".to_string(),
        ))),
        _ => Ok(()),
    }
}

#[uniffi::export]
pub fn func_with_error_no_data(input: u32) -> Result<(), TestErrorNoData> {
    match input {
        0 => Err(TestErrorNoData::Failure1),
        1 => Err(TestErrorNoData::Failure2),
        2 => Err(TestErrorNoData::Failure3),
        _ => Ok(()),
    }
}
