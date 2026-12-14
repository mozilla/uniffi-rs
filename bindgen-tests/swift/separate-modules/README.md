# A Swift-only test for uniffi components

This tests that the generated Swift for a crate that uses another crate's types compiles and runs
when each crate's `.swift` file is compiled into its own Swift module (`generate_module_imports`).
The external types live in `separate-modules-source`, whose bindings are the `SeparateModulesSource`
module; this crate's bindings are the `SeparateModules` module, which imports it.
