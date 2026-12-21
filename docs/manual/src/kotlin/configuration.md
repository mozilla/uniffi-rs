# Configuration

The generated Kotlin modules can be configured using a `uniffi.toml` configuration file.

## Available options

| Configuration name           | Default                  | Description |
|------------------------------|--------------------------|------------ |
| `package_name`               | `uniffi`                 | The Kotlin package name - ie, the value used in the `package` statement at the top of generated files. |
| `cdylib_name`                | `uniffi_{namespace}`[^1] | The name of the compiled Rust library containing the FFI implementation (not needed when using `generate --library`). |
| `loader_function`            | Unset                    | [Custom library loader](#custom-library-loader) for `uniffi-bindgen-kotlin-jni` only. |
| `generate_immutable_records` | `false`                  | Whether to generate records with immutable fields (`val` instead of `var`). |
| `mutable_records`            | `[]`                     | A list of record names that should remain mutable (`var`) even when `generate_immutable_records` is `true`. |
| `custom_types`               |                          | A map which controls how custom types are exposed to Kotlin. See the [custom types section of the manual](../types/custom_types.md#custom-types-in-the-bindings-code)|
| `external_packages`          |                          | A map of packages to be used for the specified external crates. The key is the Rust crate name, the value is the Kotlin package which will be used referring to types in that crate. See the [external types section of the manual](../types/remote_ext_types.md#kotlin)
| `rename`                     |                          | A map to rename types, functions, methods, and their members in the generated Kotlin bindings. See the [renaming section](../renaming.md).
| `android`                    | `false`                  | Used to toggle on Android specific optimizations
| `android_cleaner`            | `android`                | Use the [`android.system.SystemCleaner`](https://developer.android.com/reference/android/system/SystemCleaner) instead of [`java.lang.ref.Cleaner`](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/lang/ref/Cleaner.html). Fallback in both instances is the one shipped with JNA.
| `kotlin_target_version`      | `"x.y.z"`                | When provided, it will enable features in the bindings supported for this version. The build process will fail if an invalid format is used.
| `java_8_compatible`          | `false`                  | Ensures generated code is compatible with Java 8, at the cost of some performance.  Set this on Android if your minSdk is below 28.|
| `unconfined_async_callbacks` | `false` | Launch async callback interface methods with `Dispatchers.Unconfined` instead of `Dispatchers.Default` (JNA and JNI). |
| `omit_checksums`             | `false`                  | Whether to omit checking the library checksums as the library is initialized. Changing this will shoot yourself in the foot if you mixup your build pipeline in any way, but might speed up initialization.

## Custom library loader

Only `uniffi-bindgen-kotlin-jni` supports `loader_function`.
By default, the generated bindings call `System.loadLibrary` to load the native library by name.
To use your own loader, set `loader_function` to the fully qualified name of a Kotlin function.
Omit the parentheses.

```toml
# uniffi.toml
[bindings.kotlin]
loader_function = "demo.loadPrivateCopy"
```

With this configuration, the bindings call `demo.loadPrivateCopy()` with no arguments during initialization.
The library must be loaded when the function returns.
For example, the function can call `System.load` with an absolute path.
You can omit `cdylib_name` when using a custom loader.

If multiple crates in the same library set `loader_function`, they must specify the same function.

## Async callback dispatch

By default, both JNA and JNI launch async callback interface methods on
`Dispatchers.Default`. Set `unconfined_async_callbacks = true` under
`[bindings.kotlin]` to use `Dispatchers.Unconfined`. This can avoid a dispatch
to a worker when a callback completes without suspending.

With `Unconfined`, a callback can start inline and run up to its first
suspension before the Rust `poll` that started it returns. This can be any
poll of the outer future. Later polls of the same callback future check for
its result without launching the callback again.

If the outer future directly awaits the callback, it can start on the Kotlin
caller's thread, including the UI thread. If a task spawned with
`tokio::spawn` awaits it, the callback can start on a Tokio worker.
After suspension, the suspending operation determines where the
callback resumes. The Kotlin caller's coroutine context or the Rust task's
executor still determines where the respective future is polled again.

Even a non-blocking callback can synchronously re-enter Rust before the
current `poll` returns. For example, if Rust holds a mutable borrow of a
thread-local `RefCell` during that poll, a callback that calls back into Rust
and borrows the same cell can panic. Keep the default unless your code can
handle inline re-entry. Neither dispatcher guarantees serialized access.

## Example

Custom types
```toml
# Assuming a Custom Type named URL using a String as the builtin.
[bindings.kotlin.custom_types.Url]
# Name of the type in the Kotlin code
type_name = "URL"
# Classes that need to be imported
imports = [ "java.net.URI", "java.net.URL" ]
# Functions to convert between strings and URLs
into_custom = "URI({}).toURL()"
from_custom = "{}.toString()"
```

External types
```toml
[bindings.kotlin.external_packages]
# This specifies that external types from the crate `rust-crate-name` will be referred by by the package `"kotlin.package.name`.
rust-crate-name = "kotlin.package.name"
```
