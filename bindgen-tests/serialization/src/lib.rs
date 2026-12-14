/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

#[derive(uniffi::Error, Debug)]
pub enum SimpleError {
    InvalidInput,
    OsError,
}

#[derive(uniffi::Enum)]
pub enum SimpleEnum {
    One,
    Two,
}

#[repr(u8)]
#[derive(uniffi::Enum)]
pub enum ReprU8 {
    One = 1,
    Two = 0x2,
}

#[derive(uniffi::Enum)]
pub enum ComplexEnum {
    None,
    String(String),
    Int(i64),
    All { s: String, i: i64 },
    Vec(Vec<String>),
}

#[derive(uniffi::Record)]
pub struct SimpleRecord {
    string: String,
    boolean: bool,
    integer: i32,
    float_var: f64,
    vec: Vec<bool>,
}

#[derive(uniffi::Record)]
pub struct RecordWithOptionals {
    string: Option<String>,
    boolean: Option<bool>,
    integer: Option<i32>,
    float_var: Option<f64>,
    vec: Option<Vec<String>>,
}

#[derive(uniffi::Record)]
pub struct MultiLayerRecord {
    simple_enum: SimpleEnum,
    repr_u8: ReprU8,
    simple_record: SimpleRecord,
}

// Used to test serialization with recursive types.
#[derive(uniffi::Enum)]
pub enum Tree {
    Node { left: Box<Tree>, right: Box<Tree> },
    Leaf(i32),
}

#[derive(uniffi::Record)]
pub struct RecordWithSet {
    set: HashSet<String>,
}

// The types below usually can't be serialized.

#[derive(uniffi::Object)]
pub struct Thing;

// One variant holds an object, so the whole enum isn't annotated.
#[derive(uniffi::Enum)]
pub enum Mixed {
    Plain(i32),
    Holds(Arc<Thing>),
}

// `java.time.Instant` and `java.time.Duration` in Kotlin.
#[derive(uniffi::Record)]
pub struct RecordWithTime {
    at: SystemTime,
    after: Duration,
}

// Mapped to `java.util.UUID` in `uniffi.toml`.
pub struct Guid(String);

uniffi::custom_type!(Guid, String, {
    lower: |guid| guid.0,
    try_lift: |s| Ok(Guid(s)),
});

#[derive(uniffi::Record)]
pub struct RecordWithGuid {
    id: Guid,
}

uniffi::include_scaffolding!("codable_test");
