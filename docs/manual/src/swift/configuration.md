# Configuration

The generated Swift module can be configured using a `uniffi.toml` configuration file.

## Available options

The configurations prefixed with `experimental_` should be regarded as unstable and
more likely to change than other configurations.

| Configuration name                   | Default                  | Description                                                                                                                                                                                                 |
| ------------------------------------ | ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `cdylib_name`                        | `uniffi_{namespace}`[^1] | The name of the compiled Rust library containing the FFI implementation (not needed when using `generate --library`).                                                                                       |
| `module_name`                        | `{namespace}`[^1]        | The name of the Swift module containing the high-level foreign-language bindings.                                                                                                                           |
| `ffi_module_name`                    | `{module_name}FFI`       | The name of the lower-level C module containing the FFI declarations.                                                                                                                                       |
| `ffi_module_filename`                | `{ffi_module_name}`      | The filename stem for the lower-level C module containing the FFI declarations.                                                                                                                             |
| `generate_module_map`                | `true`                   | Whether to generate a `.modulemap` file for the lower-level C module with FFI declarations. (ignored by `uniffi-bindgen-swift`)                                                                             |
| `omit_argument_labels`               | `false`                  | Whether to omit argument labels in Swift function definitions.                                                                                                                                              |
| `generate_immutable_records`         | `false`                  | Whether to generate records with immutable fields (`let` instead of `var`).                                                                                                                                 |
| `mutable_records`                    | `[]`                     | A list of record names that should remain mutable (`var`) even when `generate_immutable_records` is `true`.                                                                                                 |
| `custom_types`                       |                          | A map which controls how custom types are exposed to Swift. See the [custom types section of the manual](../types/custom_types.md#custom-types-in-the-bindings-code)                                        |
| `rename`                             |                          | A map to rename types, functions, methods, and their members in the generated Swift bindings. See the [renaming section](../renaming.md).                                                                   |
| `omit_localized_error_conformance`   | `false`                  | Whether to make generated error types conform to `LocalizedError`.                                                                                                                                          |
| `generate_case_iterable_conformance` | `false`                  | Whether to make simple generated enum and error types conform to `CaseIterable`.                                                                                                                            |
| `generate_codable_conformance`       | `false`                  | Whether to make generated record, enum and error types conform to `Codable`.                                                                                                                                |
| `generate_codable_types`             | `[]`                     | A list of record and enum names to make `Codable` without enabling `generate_codable_conformance`. Records and enums they reference must be listed too, and they can't reference objects; otherwise generation fails. Enums used as errors are supported.|
| `omit_checksums`                     | `false`                  | Whether to omit checking the library checksums as the library is initialized. Changing this will shoot yourself in the foot if you mixup your build pipeline in any way, but might speed up initialization. |
| `link_frameworks`                    | `[]`                     | The extra frameworks to link this binary against, such as `CoreBluetooth` or `CoreAudio`. Usually only used for interacting with native platform libraries.                                                 |
| `separate_modules_per_crate`         | `false`                  | Whether to import the Swift module of each external type's crate. Set this if your build system compiles the `.swift` file for each crate into its own module. See [Compiling a Swift module](./module.md#one-module-per-crate). |
| `isolation_override`                 |                          | Set to `"nonisolated"` to mark every generated declaration `nonisolated`. Set this if the bindings are compiled into a module whose default actor isolation is `MainActor`, as in new Xcode 26 projects. The generated code then needs Swift 6.1 or later. |

[^1]: `namespace` is the top-level namespace from your UDL file.

## Example

```toml
[bindings.swift]
cdylib_name = "mycrate_ffi"
omit_argument_labels = true
```
