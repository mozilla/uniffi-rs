/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Helpers for data returned by cargo_metadata. Note that this doesn't
//! execute cargo_metadata, just parses its output.

use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};
use cargo_metadata::Package;
use std::collections::{HashMap, HashSet};

use crate::{
    bindgen_paths::SourceCrate, normalize_crate_name, BindgenPathsLayer, CargoMetadataOptions,
};

#[derive(Debug, Clone, Default)]
pub struct CrateConfigSupplier {
    /// Map crates names to Package instances
    package_map: HashMap<String, Package>,
    /// Map library target names to Package instances
    lib_to_package_map: HashMap<String, Package>,
    options: CargoMetadataOptions,
    build_script_mode: bool,
}

impl CrateConfigSupplier {
    pub fn from_cargo_metadata_command(
        cmd: cargo_metadata::MetadataCommand,
        options: CargoMetadataOptions,
    ) -> Result<Self> {
        Ok(Self::from_cargo_metadata(
            cmd.exec().context("error running cargo metadata")?,
            options,
        ))
    }

    pub fn from_cargo_metadata(
        metadata: cargo_metadata::Metadata,
        options: CargoMetadataOptions,
    ) -> Self {
        let lib_to_package_map = metadata
            .packages
            .iter()
            .cloned()
            .filter_map(|p| {
                let target = p.targets.iter().find(|t| {
                    !t.is_bin()
                        && !t.is_example()
                        && !t.is_test()
                        && !t.is_bench()
                        && !t.is_custom_build()
                })?;
                Some((normalize_crate_name(&target.name), p))
            })
            .collect();
        Self {
            package_map: metadata
                .packages
                .into_iter()
                .map(|p| (normalize_crate_name(&p.name), p))
                .collect(),
            lib_to_package_map,
            options,
            build_script_mode: false,
        }
    }

    fn get_package(&self, crate_name: &str) -> Option<&Package> {
        self.package_map
            .get(&normalize_crate_name(crate_name))
            .inspect(|p| {
                if self.build_script_mode {
                    println!("cargo::rerun-if-changed={}", p.manifest_path)
                }
            })
    }

    fn get_package_by_library_name(&self, library_name: &str) -> Option<&Package> {
        self.lib_to_package_map
            .get(&normalize_crate_name(library_name))
            .inspect(|p| {
                if self.build_script_mode {
                    println!("cargo::rerun-if-changed={}", p.manifest_path)
                }
            })
    }

    fn get_crate_root(&self, crate_name: &str) -> Option<&Utf8Path> {
        // Some code uses the library name and other code uses the package name to identify crates,
        // let's try with both.
        let pkg = self
            .get_package(crate_name)
            .or_else(|| self.get_package_by_library_name(crate_name))?;
        Some(pkg.manifest_path.parent().unwrap())
    }

    /// Add a feature to `feature_map`, and all the features it enables.
    fn add_feature(
        &self,
        feature_map: &mut HashMap<String, HashSet<String>>,
        crate_name: &str,
        feature: &str,
    ) {
        if !feature_map
            .entry(normalize_crate_name(crate_name))
            .or_default()
            .insert(feature.to_string())
        {
            // `insert` returned false: the feature was already in `feature_map`, so the features it
            // enables are too.
            return;
        }
        let Some(package) = self.get_package(crate_name) else {
            return;
        };
        for value in package.features.get(feature).into_iter().flatten() {
            if let Some((dep_name, dep_feature)) = value.split_once('/') {
                let dep_name = dep_name.trim_end_matches('?');
                let dep = package
                    .dependencies
                    .iter()
                    .find(|d| d.rename.as_deref().unwrap_or(&d.name) == dep_name);
                if let Some(dep) = dep {
                    self.add_feature(feature_map, &dep.name, dep_feature);
                }
            } else if !value.starts_with("dep:") {
                self.add_feature(feature_map, crate_name, value);
            }
        }
    }
}

// Newer trait for finding crate roots and paths
impl BindgenPathsLayer for CrateConfigSupplier {
    fn get_crate_root(&self, crate_name: &str) -> Option<Utf8PathBuf> {
        self.get_crate_root(crate_name).map(Utf8Path::to_path_buf)
    }

    fn get_cdylib_name(&self, crate_name: &str) -> Option<String> {
        let pkg = self.get_package(crate_name)?;
        pkg.targets
            .iter()
            .find(|t| t.is_cdylib())
            .map(|t| t.name.clone())
    }

    fn get_source_crates(&self, source_crate: &str) -> Option<Vec<SourceCrate>> {
        let source_crate = normalize_crate_name(source_crate);
        // Packages to process
        let mut todo_stack = vec![source_crate.clone()];
        // Packages we've already processed
        let mut seen = HashSet::new();
        // Map normalized crate names to enabled features
        //
        // We need to calculate features ourselves because of
        // https://github.com/rust-lang/cargo/issues/7754
        let mut feature_map: HashMap<String, HashSet<String>> = HashMap::new();
        // Source crates found
        let mut found = vec![];

        let mut exclude = HashSet::new();
        while let Some(crate_name) = todo_stack.pop() {
            if !seen.insert(crate_name.clone()) {
                continue;
            }
            let Some(package) = self.get_package(&crate_name) else {
                continue;
            };
            if crate_name == source_crate {
                exclude = build_exclude(package);
            }
            if should_parse_package(package, &exclude) {
                if let Some((crate_name, src_path)) = find_src_lib(package) {
                    found.push((package.name.to_string(), crate_name, src_path.clone()));
                }
            }

            if crate_name == source_crate {
                for feature in package.features.keys().filter(|f| *f != "default") {
                    if self.options.all_features || self.options.features.contains(feature) {
                        self.add_feature(&mut feature_map, &crate_name, feature);
                    }
                }
                if !self.options.no_default_features {
                    self.add_feature(&mut feature_map, &crate_name, "default");
                }
            }

            for dep in package.dependencies.iter() {
                for feature in &dep.features {
                    self.add_feature(&mut feature_map, &dep.name, feature);
                }
                if dep.uses_default_features {
                    self.add_feature(&mut feature_map, &dep.name, "default");
                }
                todo_stack.push(normalize_crate_name(&dep.name));
            }
        }

        Some(
            found
                .into_iter()
                .map(|(package_name, crate_name, src_path)| {
                    let mut features: Vec<String> = feature_map
                        .remove(&normalize_crate_name(&package_name))
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|f| f != "default")
                        .collect();
                    features.sort();
                    SourceCrate {
                        package_name,
                        crate_name,
                        features,
                        src_path,
                    }
                })
                .collect(),
        )
    }

    fn get_remote_source_crate(&self, source_crate: &str, crate_name: &str) -> Option<SourceCrate> {
        let exclude = build_exclude(self.get_package(source_crate)?);
        let package = self
            .get_package(crate_name)
            .or_else(|| self.get_package_by_library_name(crate_name))?;
        if !can_parse_package(package, &exclude) {
            return None;
        }
        let (crate_name, src_path) = find_src_lib(package)?;
        Some(SourceCrate {
            package_name: package.name.to_string(),
            crate_name,
            // We only resolve paths to the items of this crate, so we don't work out which
            // features the dependency graph enables.  This means that we can't find items behind
            // a feature that a UniFFI crate enabled.  For those, only the path from the `use`
            // statement or type alias next to the remote type resolves to it.
            features: package.features.get("default").cloned().unwrap_or_default(),
            src_path,
        })
    }

    fn set_build_script_mode(&mut self, mode: bool) {
        self.build_script_mode = mode;
    }
}

fn should_parse_package(package: &Package, exclude: &HashSet<String>) -> bool {
    let depends_on_uniffi = package.dependencies.iter().any(|d| d.name == "uniffi");

    depends_on_uniffi && can_parse_package(package, exclude)
}

/// Check that `skip_parsing` and `exclude_packages` allow parsing a package
///
/// This is the only check for packages that remote types are declared for,
/// since those don't depend on UniFFI.
fn can_parse_package(package: &Package, exclude: &HashSet<String>) -> bool {
    let skip_parsing = package
        .metadata
        .pointer("/uniffi/skip_parsing")
        .map(|v| {
            v.as_bool().unwrap_or_else(|| {
                panic!(
                    "uniffi::skip_parsing not a bool (package: {})",
                    package.name
                )
            })
        })
        .unwrap_or_default();
    let excluded = exclude.contains(&package.name.replace("-", "_"));

    !skip_parsing && !excluded
}

fn build_exclude(package: &Package) -> HashSet<String> {
    let mut exclude = HashSet::new();
    if let Some(value) = package.metadata.pointer("/uniffi/exclude_packages") {
        let list = value.as_array().unwrap_or_else(|| {
            panic!(
                "uniffi::exclude_packages not a list (package: {})",
                package.name
            )
        });
        for v in list {
            exclude.insert(
                v.as_str()
                    .unwrap_or_else(|| {
                        panic!(
                            "uniffi::exclude_packages not a list of strings (package: {})",
                            package.name
                        )
                    })
                    .replace("-", "_"),
            );
        }
    }
    exclude
}

fn find_src_lib(package: &Package) -> Option<(String, Utf8PathBuf)> {
    package
        .targets
        .iter()
        .find(|t| t.is_lib() || t.is_rlib() || t.is_cdylib() || t.is_staticlib())
        .map(|t| (t.name.clone(), t.src_path.clone()))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn source_crate_features_follow_feature_tables() {
        let mut cmd = cargo_metadata::MetadataCommand::new();
        cmd.manifest_path(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/test/my-app/Cargo.toml"
        ))
        .other_options(vec!["--offline".to_string()]);
        let supplier =
            CrateConfigSupplier::from_cargo_metadata_command(cmd, CargoMetadataOptions::default())
                .unwrap();

        for source_crate in ["my-app", "my_app"] {
            let features: HashMap<_, _> = supplier
                .get_source_crates(source_crate)
                .unwrap()
                .into_iter()
                .map(|c| (c.package_name, c.features))
                .collect();
            assert_eq!(features["my-app"], ["http", "net"], "{source_crate}");
            assert_eq!(features["my-dep"], ["extra", "more"], "{source_crate}");
        }
    }
}
