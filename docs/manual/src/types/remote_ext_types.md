# Remote and External types

Remote and external types can help solve some advanced use-cases when using UniFFI.
They are grouped this section, since they're often used together.

# Remote types

"Remote types" refer to types defined in other crates that do not use UniFFI.
This normally means types from crates that you depend on but don't control.
Remote types require extra handling to use them in UniFFI APIs, because of Rust's [orphan rule](https://doc.rust-lang.org/book/traits.html#rules-for-implementing-traits).
See https://github.com/mozilla/uniffi-rs/tree/main/examples/remote-types for example code.

In general, using remote types in UniFFI requires writing a type definition that mirrors the real definition found in the remote crate.

## Proc-macros

```rust

// Type aliases can be used to give remote types nicer names when exposed in the UniFFI api.
type LogLevel = log::Level;

// Write a definition that mirrors the definition from the remote crate and wrap it with `[uniffi::remote(<kind>)]`.
//
// - UniFFI will generate the FFI scaffolding code for the item, but will not output the item itself
//   (since the real item is defined in the remote crate).
// - `<kind>` can be any parameter that's valid for `uniffi::derive()`.
#[uniffi::remote(Enum)]
enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}
```

Traits go through `#[uniffi::export]` rather than `#[uniffi::remote]`, so they use a `remote`
argument instead:

```rust
// As above, this mirrors the definition from the remote crate; UniFFI generates the scaffolding
// but doesn't output the trait itself.
#[uniffi::export(remote)]
pub trait Logger: Send + Sync {
    fn log(&self, message: String);
}
```

## UDL

Wrap the definition with `[Remote]` attribute:

```idl
[Remote]
enum LogLevel {
    "Error",
    "Warn",
    "Info",
    "Debug",
    "Trace",
};

[Trait, Remote]
interface Logger {
    void log(string message);
};
```

## Remote traits can't be foreign

Supporting foreign implementations of a trait requires UniFFI to change the trait,
which is impossible for a trait defined externally. `#[uniffi::export(remote, foreign)]` and
`[Trait, Remote, WithForeign]` are therefore errors — only Rust can implement a remote trait.

At time of writing, the change made to a non-remote trait is a new method:
```
#[doc(hidden)]
fn uniffi_foreign_handle(&self) { ... }
```

# External Types

"External types" refer to types defined in other crates that use UniFFI.
This normally means types from other crates in your workspace.

Proc-macros typically use external types automatically, but UDL needs them described.

Bindings-level internal errors (`InternalError` / `InternalException`) are defined by the crate that owns the type — Ruby mixins and Python/Kotlin converters raise that crate's class, not the consumer's.

## Proc-macros

Proc-macro-based code can use external types automatically, without any extra code.

## UDL

Suppose you depend on the `DemoDict` type from another UniFFIed crate in your workspace.
You can reference this type by using the `[External]` attribute to wrap a typedef describing the concrete type.

```idl
[External="demo_crate"]
typedef dictionary DemoDict;

// Now define our own dictionary which references the external type.
dictionary ConsumingDict {
  DemoDict demo_dict;
  boolean another_bool;
};
```

Supported values for the typedef type:

* Enums: `enum`
* Records: `record`, `dictionary` or `struct`
* Objects: `object`, `impl` or `interface`
* Traits: `trait`, `callback` or `trait_with_foreign`
* Custom types: `custom`

# Special cases for remote types

There are a few cases where remote types require extra handling in addition to the rules above.

## Remote + External types

Types that are remote and external require a `use_remote_type!` macro call.

If `crate_a` defines [IpAddr](https://doc.rust-lang.org/std/net/enum.IpAddr.html) as a remote type, then `crate_b` can use that type with the following Rust code:

```rust
uniffi::use_remote_type!(crate_a::IpAddr);
```

## UDL

UDL-users will also need to add the external type definition:

```idl
[External="crate_a"]
typedef enum IpAddr;
```

## Remote custom types

Types that are remote and custom require using the `remote` attribute with the `custom_type!` macro.

```rust

uniffi::custom_type!(StructFromOtherCrate, String, {
    remote,
    lower: |s| s.to_string(),
    try_lift: |s| StructFromOtherCrate::try_from_string(s),
});
```

## Foreign bindings

The foreign bindings will also need to know how to access the external type,
which varies slightly for each language:

### Kotlin

By default, UniFFI assumes that the Kotlin module name matches the Rust crate name, but this can be configured in `uniffi.toml` with an entry like this:

```
[bindings.kotlin.external_packages]
# Map the crate names from [External={name}] into Kotlin package names
rust-crate-name = "kotlin.package.name"
```

### Swift

By default, you must compile all generated `.swift` files together in a single
module since the generated code expects that it can access external types
without importing them.

To compile each crate's `.swift` file into a Swift module of its own instead, set
`separate_modules_per_crate` in the `uniffi.toml` of each crate that uses external types:

```toml
[bindings.swift]
separate_modules_per_crate = true
```

The generated code then has an `import` of the Swift module of each crate whose types it uses, so
those modules must be built first and be visible to the compiler.
In library mode (`generate --library [path-to-cdylib]`) the module of each crate is that crate's
configured `module_name`.
Otherwise UniFFI assumes the crate's namespace, the default `module_name`, which can be overridden
in `uniffi.toml` with an entry like this:

```toml
[bindings.swift.external_modules]
# Map the crate names into Swift module names
rust_crate_name = "SwiftModuleName"
```

The generated code calls the external types' converters (`FfiConverterType{Name}`,
`FfiConverterType{Name}_lift` and `FfiConverterType{Name}_lower`) and the external crate's
`uniffiEnsure{Crate}Initialized()`, which are always `public`.
Each compile must see the FFI module of every crate it imports, for example through one
`.modulemap` file that declares every crate's FFI module.

### Ruby

For Ruby, external types are supported in library mode
(`generate --library [path-to-cdylib]`). Single-UDL generation (`generate [udl-path]`)
is not supported for external types, as the generator cannot resolve types from
other crates without their compiled scaffolding metadata; bindgen errors rather
than emitting incomplete bindings. Library mode generates
all bindings files together and uses `require` to pull in external modules at runtime.

The defining crate's Ruby `module` name defaults to the UniFFI namespace converted
to UpperCamelCase. Set `[bindings.ruby.module_name]` on that crate to change it.
Library mode copies each peer's `module_name` into the consumer's
`[bindings.ruby.external_packages]` map. A consumer-side entry is optional and
must match; a mismatch is a bindgen error. `require` paths still use the
namespace / `.rb` filename (references only):

```
# defining crate
[bindings.ruby]
module_name = "RubyModuleName"

# consumer (optional in library mode; must match the defining crate)
[bindings.ruby.external_packages]
# Map crate names from [External={name}] / Cargo.toml into Ruby module names.
# `rust-crate-name` and `rust_crate_name` are the same key.
rust-crate-name = "RubyModuleName"
```

See the [Ruby configuration](../ruby/configuration.md) page for more details.
