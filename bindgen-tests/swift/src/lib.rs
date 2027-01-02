/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

extern crate uniffi_bindgen_tests;

#[cfg(test)]
mod test {
    use std::{
        env::consts::{DLL_PREFIX, DLL_SUFFIX},
        fs,
        io::Write,
        process::Command,
        sync::OnceLock,
    };

    use camino::{Utf8Path, Utf8PathBuf};

    use uniffi::TargetLanguage;
    use uniffi_bindgen::test_util;

    #[test]
    fn test_simple_fns() {
        run_tests("tests/simple_fns.swift");
    }

    #[test]
    fn test_primitive_types() {
        run_tests("tests/primitive_types.swift");
    }

    #[test]
    fn test_records() {
        run_tests("tests/records.swift");
    }

    #[test]
    fn test_collections() {
        run_tests("tests/collections.swift");
    }

    #[test]
    fn test_options() {
        run_tests("tests/options.swift");
    }

    #[test]
    fn test_enums() {
        run_tests("tests/enums.swift");
    }

    #[test]
    fn test_interfaces() {
        run_tests("tests/interfaces.swift");
    }

    #[test]
    fn test_errors() {
        run_tests("tests/errors.swift");
    }

    #[test]
    fn test_callback_interfaces() {
        run_tests("tests/callback_interfaces.swift");
    }

    #[test]
    fn test_futures() {
        run_tests("tests/futures.swift");
    }

    #[test]
    fn test_trait_interfaces() {
        run_tests("tests/trait_interfaces.swift");
    }

    #[test]
    fn test_defaults() {
        run_tests("tests/defaults.swift");
    }

    #[test]
    fn test_methods() {
        run_tests("tests/methods.swift");
    }

    #[test]
    fn test_references() {
        run_tests("tests/references.swift");
    }

    #[test]
    fn test_custom_types() {
        run_tests("tests/custom_types.swift");
    }

    #[test]
    fn test_external_types() {
        run_tests("tests/external_types.swift");
    }

    #[test]
    fn test_renames() {
        run_tests("tests/renames.swift");
    }

    #[test]
    fn test_bytes() {
        run_tests("tests/bytes.swift");
    }

    #[test]
    fn test_recursive_types() {
        run_tests("tests/recursive_types.swift");
    }

    #[test]
    fn test_time() {
        run_tests("tests/time.swift");
    }

    #[test]
    fn test_rust_traits() {
        run_tests("tests/rust_traits.swift");
    }

    #[test]
    fn test_large_args() {
        run_tests("tests/large_args.swift");
    }

    #[test]
    fn test_udl() {
        run_tests("tests/udl.swift");
    }

    // How the generated sources are compiled.  Every test runs once with each.
    #[derive(Clone, Copy, Debug)]
    enum Modules {
        // All crates in one Swift module, the default.
        Single,
        // One Swift module per crate, with `separate_modules_per_crate`.
        PerCrate,
        // One Swift module, isolated to the main actor by default like in new Xcode projects.  The
        // bindings opt out with `isolation_override`.
        MainActor,
    }

    // The generated Swift modules, each after the modules it imports.
    const SWIFT_MODULES: &[&str] = &[
        "ext_types_renamed",
        "uniffi_bindgen_tests_mid_types",
        "uniffi_bindgen_tests",
    ];

    impl Modules {
        fn test_dir(self) -> &'static Utf8Path {
            static SINGLE: OnceLock<Utf8PathBuf> = OnceLock::new();
            static PER_CRATE: OnceLock<Utf8PathBuf> = OnceLock::new();
            static MAIN_ACTOR: OnceLock<Utf8PathBuf> = OnceLock::new();
            match self {
                Self::Single => SINGLE.get_or_init(|| self.setup("swift", None)),
                Self::PerCrate => PER_CRATE.get_or_init(|| {
                    self.setup(
                        "swift-separate-modules",
                        Some("separate-modules.toml".into()),
                    )
                }),
                Self::MainActor => MAIN_ACTOR.get_or_init(|| {
                    self.setup("swift-main-actor", Some("isolation-override.toml".into()))
                }),
            }
        }

        fn setup(self, dir_name: &str, config: Option<Utf8PathBuf>) -> Utf8PathBuf {
            let temp_dir = test_util::setup_test_dir(dir_name);
            test_util::build_library(
                &temp_dir,
                "uniffi-bindgen-tests-swift",
                test_util::LibraryOptions::default(),
            );
            test_util::generate_sources_with_config(&temp_dir, TargetLanguage::Swift, config);
            test_util::copy_test_sources(&temp_dir, "tests/*.swift");
            combine_module_maps(&temp_dir);
            match self {
                Self::Single => {
                    compile_module(&temp_dir, "uniffi_bindgen_tests", SWIFT_MODULES, &[], &[])
                }
                Self::PerCrate => {
                    for (i, module) in SWIFT_MODULES.iter().enumerate() {
                        compile_module(&temp_dir, module, &[module], &SWIFT_MODULES[..i], &[]);
                    }
                }
                Self::MainActor => compile_module(
                    &temp_dir,
                    "uniffi_bindgen_tests",
                    SWIFT_MODULES,
                    &[],
                    // Isolation errors are only warnings before Swift 6, so always use that version.
                    // The rest is what Xcode's "Approachable Concurrency" setting enables.
                    &[
                        "-swift-version",
                        "6",
                        "-default-isolation",
                        "MainActor",
                        "-enable-upcoming-feature",
                        "InferIsolatedConformances",
                        "-enable-upcoming-feature",
                        "NonisolatedNonsendingByDefault",
                    ],
                ),
            }
            temp_dir
        }

        fn libraries(self) -> &'static [&'static str] {
            match self {
                Self::Single | Self::MainActor => &["uniffi_bindgen_tests"],
                Self::PerCrate => SWIFT_MODULES,
            }
        }
    }

    // We need something better than this env var, but it's a reasonable start.
    fn swift_version() -> String {
        std::env::var("UNIFFI_TEST_SWIFT_VERSION").unwrap_or("5".to_string())
    }

    // uniffi-bindgen creates a separate modulemap for each Rust crate.
    //
    // Combine all of these into a single modulemap so that the tests will run
    fn combine_module_maps(tempdir: &Utf8Path) {
        let mut f = fs::File::create(tempdir.join("combined.modulemap")).unwrap();
        let source_filenames = [
            "uniffi_bindgen_testsFFI.modulemap",
            "ext_types_renamedFFI.modulemap",
            "uniffi_bindgen_tests_mid_typesFFI.modulemap",
        ];
        for filename in source_filenames {
            let path = tempdir.join(filename);
            let contents = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("Error reading modulemap: {path} ({e})"));
            write!(f, "{contents}").unwrap();
        }
    }

    // Compile `sources` into the Swift module `module`, which can import `dependencies`.
    fn compile_module(
        tempdir: &Utf8Path,
        module: &str,
        sources: &[&str],
        dependencies: &[&str],
        extra_args: &[&str],
    ) {
        let mut command = Command::new("swiftc");
        command
            .current_dir(tempdir)
            .arg("-module-name")
            .arg(module)
            .arg("-emit-module")
            .arg("-parse-as-library")
            // TODO(2279): Fix concurrency issues and uncomment this
            //.arg("-strict-concurrency=complete")
            .arg("-o")
            .arg(format!("{DLL_PREFIX}{module}{DLL_SUFFIX}"))
            .arg("-emit-library")
            .arg("-swift-version")
            .arg(swift_version())
            .arg("-Xcc")
            .arg(format!("-fmodule-map-file={tempdir}/combined.modulemap"))
            .arg("-I")
            .arg(tempdir)
            .arg("-L")
            .arg(tempdir)
            .args(dependencies.iter().map(|d| format!("-l{d}")))
            .args(sources.iter().map(|s| format!("{s}.swift")))
            .args(extra_args);
        let status = command
            .spawn()
            .expect("Failed to spawn `swiftc` when compiling bindings")
            .wait()
            .expect("Failed to wait for `swiftc` when compiling bindings");
        if !status.success() {
            panic!(
                "running `swiftc` to compile bindings failed ({:?})",
                command
            )
        };
    }

    fn run_tests(script_filename: &str) {
        for modules in [Modules::Single, Modules::PerCrate, Modules::MainActor] {
            println!("{script_filename} ({modules:?})");
            run_script(modules, script_filename);
        }
    }

    fn run_script(modules: Modules, script_filename: &str) {
        let tempdir = modules.test_dir();
        // Run the test script against compiled bindings
        let mut command = Command::new("swift");
        let output = command
            .current_dir(tempdir)
            .env("SWIFT_BACKTRACE", "interactive=no")
            .arg("-I")
            .arg(tempdir)
            .arg("-L")
            .arg(tempdir)
            .args(modules.libraries().iter().map(|l| format!("-l{l}")))
            .arg("-luniffi_bindgen_tests_swift")
            .arg("-swift-version")
            .arg(swift_version())
            .arg("-Xcc")
            .arg(format!("-fmodule-map-file={tempdir}/combined.modulemap"))
            .arg(script_filename)
            .output()
            .expect("Failed to spawn `swiftc` when running test script");
        // The `output()` call above sets up pipes to print stdout/stderr.  This allows it to be
        // integrated with the Rust test harness's output handling.
        if !output.stderr.is_empty() {
            println!("---------------------------------------- STDERR ----------------------------------------");
            print!("{}", String::from_utf8_lossy(&output.stderr));
            println!("----------------------------------------------------------------------------------------");
            panic!("swift outputed standard error");
        }
        print!("{}", String::from_utf8_lossy(&output.stdout));
        if !output.status.success() {
            panic!("running `swift` to run test script failed ({:?})", command)
        }
    }
}
