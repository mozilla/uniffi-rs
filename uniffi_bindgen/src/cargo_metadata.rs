/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Helpers for data returned by cargo_metadata. Note that this doesn't
//! execute cargo_metadata, just parses its output.

use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};
use cargo_metadata::Package;
use std::collections::{HashMap, HashSet};

use crate::{bindgen_paths::SourceCrate, BindgenPathsLayer, CargoMetadataOptions};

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
                Some((target.name.replace('-', "_"), p))
            })
            .collect();
        Self {
            package_map: metadata
                .packages
                .into_iter()
                .map(|p| (p.name.replace("-", "_"), p))
                .collect(),
            lib_to_package_map,
            options,
            build_script_mode: false,
        }
    }

    fn get_package(&self, crate_name: &str) -> Option<&Package> {
        self.package_map
            .get(&crate_name.replace("-", "_"))
            .inspect(|p| {
                if self.build_script_mode {
                    println!("cargo::rerun-if-changed={}", p.manifest_path)
                }
            })
    }

    fn get_package_by_library_name(&self, library_name: &str) -> Option<&Package> {
        self.lib_to_package_map
            .get(&library_name.replace("-", "_"))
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

    /// Add the features that the enabled features enable in turn, following the
    /// `[features]` tables of each package until nothing changes.
    ///
    /// `feature` enables another feature of the same package and `dep/feature` (or
    /// `dep?/feature`) a feature of a dependency. `dep:name` entries and the names of
    /// optional dependencies don't enable any features, so they're ignored.
    fn enable_implied_features(&self, feature_map: &mut HashMap<String, HashSet<String>>) {
        let mut todo: Vec<(String, String)> = feature_map
            .iter()
            .flat_map(|(crate_key, features)| {
                features.iter().map(move |f| (crate_key.clone(), f.clone()))
            })
            .collect();
        while let Some((crate_key, feature)) = todo.pop() {
            let Some(package) = self.get_package(&crate_key) else {
                continue;
            };
            let Some(implied) = package.features.get(&feature) else {
                continue;
            };
            for value in implied {
                let (target_key, target_feature) = match value.split_once('/') {
                    Some((dep, f)) => {
                        // `dep` is the name the dependency has in this package, which
                        // differs from the package name if the dependency is renamed.
                        let dep = dep.trim_end_matches('?');
                        let package_name = package
                            .dependencies
                            .iter()
                            .find(|d| d.rename.as_deref().unwrap_or(&d.name) == dep)
                            .map_or(dep, |d| d.name.as_str());
                        (package_name.replace('-', "_"), f)
                    }
                    None if value.starts_with("dep:") => continue,
                    None => (crate_key.clone(), value.as_str()),
                };
                if feature_map
                    .entry(target_key.clone())
                    .or_default()
                    .insert(target_feature.to_string())
                {
                    todo.push((target_key, target_feature.to_string()));
                }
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
        // Crates are keyed by their package name with `-` replaced by `_`, so that
        // `src:my-app` and `src:my_app` find the same features.
        let key = |name: &str| name.replace('-', "_");
        let source_key = key(source_crate);
        // Packages to process
        let mut todo_stack = vec![source_key.clone()];
        // Packages we've already processed
        let mut seen = HashSet::new();
        // Map crate names to features explicitly enabled
        //
        // We need to calculate features ourselves because of
        // https://github.com/rust-lang/cargo/issues/7754
        let mut feature_map: HashMap<String, HashSet<String>> = HashMap::new();
        // Should we enable default features for a crate?
        let mut enable_default_features: HashSet<String> = HashSet::new();
        // Source crates found
        let mut found = vec![];

        let mut exclude = HashSet::new();
        while let Some(crate_key) = todo_stack.pop() {
            if !seen.insert(crate_key.clone()) {
                continue;
            }
            let Some(package) = self.get_package(&crate_key) else {
                continue;
            };
            if crate_key == source_key {
                exclude = build_exclude(package);
            }
            if should_parse_package(package, &exclude) {
                if let Some((crate_name, src_path)) = find_src_lib(package) {
                    found.push((package.name.to_string(), crate_name, src_path.clone()));
                }
            }

            for dep in package.dependencies.iter() {
                feature_map
                    .entry(key(&dep.name))
                    .or_default()
                    .extend(dep.features.iter().cloned());
            }

            if crate_key == source_key {
                let package_features = package.features.keys().filter(|f| *f != "default").cloned();
                if self.options.all_features {
                    feature_map
                        .entry(crate_key.clone())
                        .or_default()
                        .extend(package_features);
                } else {
                    feature_map
                        .entry(crate_key.clone())
                        .or_default()
                        .extend(package_features.filter(|f| {
                            self.options.features.iter().any(|selected| selected == f)
                        }));
                }
                if !self.options.no_default_features {
                    enable_default_features.insert(crate_key.clone());
                }
            }

            for dep in package.dependencies.iter() {
                if dep.uses_default_features {
                    enable_default_features.insert(key(&dep.name));
                }
                todo_stack.push(key(&dep.name));
            }
        }

        for crate_key in enable_default_features {
            feature_map
                .entry(crate_key)
                .or_default()
                .insert("default".to_string());
        }
        self.enable_implied_features(&mut feature_map);

        Some(
            found
                .into_iter()
                .map(|(package_name, crate_name, src_path)| {
                    let mut features: Vec<String> = feature_map
                        .remove(&key(&package_name))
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
    use std::fs;

    fn write_crate(dir: &Utf8Path, name: &str, manifest_rest: &str) {
        fs::create_dir_all(dir.join(name).join("src")).unwrap();
        fs::write(dir.join(name).join("src/lib.rs"), "").unwrap();
        fs::write(
            dir.join(name).join("Cargo.toml"),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{manifest_rest}"
            ),
        )
        .unwrap();
    }

    #[test]
    fn source_crate_features_follow_feature_tables() {
        let dir = Utf8PathBuf::from_path_buf(
            std::env::temp_dir().join(format!("uniffi-src-features-{}", std::process::id())),
        )
        .unwrap();
        let _ = fs::remove_dir_all(&dir);
        // Stub, so that the other crates count as UniFFI crates without resolving the real one.
        write_crate(&dir, "uniffi", "");
        write_crate(
            &dir,
            "my-dep",
            r#"
[dependencies]
uniffi = { path = "../uniffi" }

[features]
extra = ["more"]
more = []
unused = []
"#,
        );
        write_crate(
            &dir,
            "my-app",
            r#"
[dependencies]
uniffi = { path = "../uniffi" }
renamed-dep = { package = "my-dep", path = "../my-dep" }

[features]
default = ["net"]
net = ["http"]
http = ["renamed-dep/extra"]
unused = []
"#,
        );

        let mut cmd = cargo_metadata::MetadataCommand::new();
        cmd.manifest_path(dir.join("my-app/Cargo.toml"))
            .other_options(vec!["--offline".to_string()]);
        let supplier =
            CrateConfigSupplier::from_cargo_metadata_command(cmd, CargoMetadataOptions::default())
                .unwrap();

        for source_crate in ["my-app", "my_app"] {
            let crates = supplier.get_source_crates(source_crate).unwrap();
            let features = |package_name: &str| {
                crates
                    .iter()
                    .find(|c| c.package_name == package_name)
                    .unwrap_or_else(|| panic!("{package_name} not found ({source_crate})"))
                    .features
                    .clone()
            };
            assert_eq!(features("my-app"), ["http", "net"], "{source_crate}");
            assert_eq!(features("my-dep"), ["extra", "more"], "{source_crate}");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
