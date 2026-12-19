/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use anyhow::{anyhow, bail, Result};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use uniffi_pipeline::Node;

// config options to customize the generated Kotlin.
#[derive(Debug, Default, Clone, Node, Serialize, Deserialize)]
pub struct Config {
    pub(super) package_name: Option<String>,
    pub(super) cdylib_name: Option<String>,
    pub(super) loader_function: Option<String>,
    pub generate_immutable_records: Option<bool>,
    #[serde(default)]
    pub mutable_records: IndexSet<String>,
    #[serde(default)]
    pub unconfined_async_callbacks: bool,
    #[serde(default)]
    pub omit_checksums: bool,
    #[serde(default)]
    pub custom_types: IndexMap<String, CustomTypeConfig>,
    #[serde(default)]
    pub android: bool,
    #[serde(default)]
    pub android_cleaner: Option<bool>,
    #[serde(default)]
    pub kotlin_target_version: Option<String>,
    #[serde(default)]
    pub java_8_compatible: bool,
    #[serde(default)]
    pub(super) exclude: Vec<String>,
    // Note: we ignore `external_packages`.  We don't need it since we process all packages at once
    // and know all the names.
}

impl Config {
    pub fn from_toml(config_toml: Option<&str>) -> Result<Self> {
        let Some(config_toml) = config_toml else {
            return Ok(Self::default());
        };

        #[derive(Deserialize, Default)]
        pub struct ToplevelConfig {
            #[serde(default)]
            bindings: BindingsConfig,
        }
        #[derive(Deserialize, Default)]
        pub struct BindingsConfig {
            #[serde(default)]
            kotlin: Config,
        }
        let top_level: ToplevelConfig = toml::from_str(config_toml)?;
        Ok(top_level.bindings.kotlin)
    }

    pub fn record_is_immutable(&self, name: &str) -> bool {
        self.generate_immutable_records == Some(true) || self.mutable_records.contains(name)
    }

    pub(crate) fn android_cleaner(&self) -> bool {
        self.android_cleaner.unwrap_or(self.android)
    }

    pub(crate) fn use_enum_entries(&self) -> bool {
        self.get_kotlin_version() >= KotlinVersion::new(1, 9, 0)
    }

    /// Returns a `Version` with the contents of `kotlin_target_version`.
    /// If `kotlin_target_version` is not defined, version `0.0.0` will be used as a fallback.
    /// If it's not valid, this function will panic.
    fn get_kotlin_version(&self) -> KotlinVersion {
        self.kotlin_target_version
            .clone()
            .map(|v| {
                KotlinVersion::parse(&v).unwrap_or_else(|_| {
                    panic!("Provided Kotlin target version is not valid: {}", v)
                })
            })
            .unwrap_or(KotlinVersion::new(0, 0, 0))
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, Node)]
#[serde(default)]
pub struct CustomTypeConfig {
    pub imports: Option<Vec<String>>,
    pub type_name: Option<String>,
    pub into_custom: String, // b/w compat alias for lift
    pub lift: String,
    pub from_custom: String, // b/w compat alias for lower
    pub lower: String,
}

// functions replace literal "{}" in strings with a specified value.
impl CustomTypeConfig {
    pub fn lift(&self, name: &str) -> String {
        let converter = if self.lift.is_empty() {
            &self.into_custom
        } else {
            &self.lift
        };
        converter.replace("{}", name)
    }
    pub fn lower(&self, name: &str) -> String {
        let converter = if self.lower.is_empty() {
            &self.from_custom
        } else {
            &self.lower
        };
        converter.replace("{}", name)
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct KotlinVersion((u16, u16, u16));

impl KotlinVersion {
    fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self((major, minor, patch))
    }

    fn parse(version: &str) -> Result<Self> {
        let components = version
            .split('.')
            .map(|n| {
                n.parse::<u16>()
                    .map_err(|_| anyhow!("Invalid version string ({n} is not an integer)"))
            })
            .collect::<Result<Vec<u16>>>()?;

        match components.as_slice() {
            [major, minor, patch] => Ok(Self((*major, *minor, *patch))),
            [major, minor] => Ok(Self((*major, *minor, 0))),
            [major] => Ok(Self((*major, 0, 0))),
            _ => bail!("Invalid version string (expected 1-3 components): {version}"),
        }
    }
}
