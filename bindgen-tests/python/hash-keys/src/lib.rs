/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct Empty {}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct ObjectField {
    pub object: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum Shape {
    Named { center: Point, radius: u32 },
    Tuple(Point, u32),
    OtherTuple(Point, u32),
    Unit,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum ObjectShape {
    Named { object: i32 },
    Tuple(i32),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum MutableShape {
    Named { radius: u32 },
    Tuple(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct SuperFieldRecord {
    pub super_value: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct MutableSuperFieldRecord {
    pub super_value: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum SuperFieldEnum {
    Named { super_value: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum ShapeWithDefaults {
    Named {
        #[uniffi(default = 1)]
        radius: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct Nested {
    pub shape: Shape,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct WithList {
    pub items: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
#[uniffi(name = "RenamedPoint")]
pub struct PointBeforeRename {
    pub x: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
#[uniffi(name = "RenamedShape")]
pub enum ShapeBeforeRename {
    Tuple(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct FrozenDefaultChild {
    #[uniffi(default = 7)]
    pub value: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct FrozenDefaults {
    #[uniffi(default = 42)]
    pub answer: u32,
    #[uniffi(default)]
    pub child: FrozenDefaultChild,
}

/// Compares and hashes `id` only.
#[derive(Clone, Debug, uniffi::Record)]
#[uniffi::export(Eq, Hash)]
pub struct ExportedEqHash {
    pub id: u32,
    pub note: String,
}

impl PartialEq for ExportedEqHash {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for ExportedEqHash {}

impl std::hash::Hash for ExportedEqHash {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
#[uniffi::export(Eq)]
pub struct ExportedEq {
    pub id: u32,
}

#[derive(uniffi::Error, Debug)]
pub enum FrozenKeyError {
    Missing { key: String },
    Tuple(String),
}

impl std::fmt::Display for FrozenKeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { key } => write!(f, "missing key: {key}"),
            Self::Tuple(message) => write!(f, "tuple error: {message}"),
        }
    }
}

impl std::error::Error for FrozenKeyError {}

#[derive(uniffi::Error, Debug)]
pub enum FrozenObjectError {
    Named { object: String },
}

impl std::fmt::Display for FrozenObjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Named { object } => write!(f, "object error: {object}"),
        }
    }
}

impl std::error::Error for FrozenObjectError {}

#[derive(uniffi::Error, Debug)]
pub enum SuperFieldError {
    Named { super_value: String },
    Tuple(String),
}

impl std::fmt::Display for SuperFieldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Named { super_value } => write!(f, "super field error: {super_value}"),
            Self::Tuple(message) => write!(f, "tuple error: {message}"),
        }
    }
}

impl std::error::Error for SuperFieldError {}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
#[uniffi::export(Eq)]
pub enum ExportedEqEnum {
    Named { id: u32 },
    Tuple(u32),
}

// Shadows Python builtins in the generated module.
#[uniffi::export]
pub fn hash() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn object() -> String {
    "not the builtin type".to_string()
}

#[uniffi::export]
pub fn super_shadow() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn isinstance() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn len() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn map() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn property() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn repr() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn str() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn r#type() -> String {
    "not the builtin".to_string()
}

#[uniffi::export]
pub fn point_labels() -> HashMap<Point, String> {
    HashMap::from([(Point { x: 1, y: 2 }, "start".to_string())])
}

#[uniffi::export]
pub fn roundtrip_point_map(map: HashMap<Point, String>) -> HashMap<Point, String> {
    map
}

#[uniffi::export]
pub fn roundtrip_point_set(set: HashSet<Point>) -> HashSet<Point> {
    set
}

#[uniffi::export]
pub fn roundtrip_empty_set(set: HashSet<Empty>) -> HashSet<Empty> {
    set
}

#[uniffi::export]
pub fn shapes() -> HashSet<Shape> {
    let center = Point { x: 1, y: 2 };
    HashSet::from([
        Shape::Named {
            center: center.clone(),
            radius: 3,
        },
        Shape::Tuple(center.clone(), 3),
        Shape::OtherTuple(center, 3),
        Shape::Unit,
    ])
}

#[uniffi::export]
pub fn roundtrip_shape_map(map: HashMap<Shape, u32>) -> HashMap<Shape, u32> {
    map
}

#[uniffi::export]
pub fn roundtrip_mutable_shape(value: MutableShape) -> MutableShape {
    value
}

#[uniffi::export]
pub fn roundtrip_shape_with_defaults(value: ShapeWithDefaults) -> ShapeWithDefaults {
    value
}

#[uniffi::export]
pub fn roundtrip_nested_set(set: HashSet<Nested>) -> HashSet<Nested> {
    set
}

#[uniffi::export]
pub fn roundtrip_with_list(value: WithList) -> WithList {
    value
}

#[uniffi::export]
pub fn roundtrip_renamed_point(value: PointBeforeRename) -> PointBeforeRename {
    value
}

#[uniffi::export]
pub fn roundtrip_renamed_shape(value: ShapeBeforeRename) -> ShapeBeforeRename {
    value
}

#[uniffi::export]
pub fn roundtrip_frozen_defaults(value: FrozenDefaults) -> FrozenDefaults {
    value
}

#[uniffi::export]
pub fn roundtrip_exported_set(set: HashSet<ExportedEqHash>) -> HashSet<ExportedEqHash> {
    set
}

#[uniffi::export]
pub fn throw_frozen_key_error() -> Result<(), FrozenKeyError> {
    Err(FrozenKeyError::Missing {
        key: "key".to_string(),
    })
}

#[uniffi::export]
pub fn roundtrip_exported_eq(value: ExportedEq) -> ExportedEq {
    value
}

#[uniffi::export]
pub fn roundtrip_exported_eq_enum(value: ExportedEqEnum) -> ExportedEqEnum {
    value
}

uniffi::setup_scaffolding!("regression_python_hash_keys");
