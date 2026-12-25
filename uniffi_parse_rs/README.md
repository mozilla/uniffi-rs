# `uniffi_parse_rs`

This crate parses Rust sources into UniFFI metadata that can then be used to generate the bindings.
This crate is experimental and not supported by any existing bindings.

# How to use it

Specify `src:[rust-crate-name]` as the source when generating bindings.
`uniffi_bindgen` will use `uniffi_parse_rs` to parse the source.

## Skipping parsing for some crates

Use the `package.metadata.uniffi` table in `Cargo.toml` to control which crates get parsed.

To skip a crate from being parsed ` use:
```
[package.metadata.uniffi]
skip_parsing = true
```

The top-level crate (i.e. the one from `src:[rust-crate-name]`) can control parsing
for it's dependencies and transitive dependencies using the `exclude_packages` config value:
```
[package.metadata.uniffi]
exclude_packages = [
    "package-one",
    "package-two",
    // ...
]
```

## Remote types

Remote types are declared for items from crates that don't depend on UniFFI.
`uniffi_parse_rs` parses those crates as well, so that it can resolve paths to the original items.
This means that exported functions can use any path to the original item,
including paths that go through a re-export or a type alias:

```
use url::Url;

#[uniffi::remote(Object)]
pub struct Url;

// In another module, this resolves to the remote type above
#[uniffi::export]
pub fn parse_url(input: String) -> url::Url { ... }
```

`skip_parsing` and `exclude_packages` also apply to these crates.
They are parsed with their default features.

If the original item can't be found, then only the path from the `use` statement or type alias
next to the remote type works, plus paths to the remote type itself.
This is always the case for `std`, since it isn't parsed.
It also happens for items that a macro generates or that are behind a feature that isn't a default one.

Remote types belong to the crate that declares them, like with the proc-macros.
Other crates need their own declaration or `use_remote_type!` before they can use the original item.
`use_remote_type!` needs the path to the remote type declaration.
A path to the original item or to a type alias is an error if the parser finds the declaration.

If the crate that defines the original item implements `From<uniffi::UnexpectedUniFFICallbackError>` for it,
then the remote types use that impl.

# What works

* `#[derive(uniffi::Record)]`, `#[derive(uniffi::Enum)]` and `#[derive(uniffi::Object)]`
* `#[uniffi::export]`
* `uniffi::custom_type!`
* Recursing through modules -- both inline and in separate source files.
* Parsing UDL and combining the metadata.
* Conditional compilation based on features and the `#[cfg]` and `#[cfg_attr]` macros
    * The attributes must be spelled out as `cfg` and `cfg_attr`.
      Renaming them via a `use` statement is not supported,
      nor is renaming other macros to `cfg` or `cfg_attr`.
* External types in the parsed crates, i.e. following `use` statements to find the source type
* Type aliases in the parsed crates

# What doesn't work

* macros or build scripts (other than the specific macros listed above).
* Parsing inside function bodies.  All items must be top-level items in their modules.
* `use` statements or Type aliases that go through crates that aren't parsed.
  Crates that remote types are declared for get parsed, see above.
* Checksum checks are currently disabled (https://github.com/mozilla/uniffi-rs/issues/2932)

# Extra requirements
* Types and functions used in the API must be `pub` and reachable from outside crates.
* Methods can't take `self` by value, use `&self` instead.
  The proc-macros accept this for records and enums, `uniffi_parse_rs` reports an error.
* The types used in macros like `remote_type!` and `custom_type!`
  must be the same types used in exported functions.
  Previously we allowed one to be a type alias of the other, but this is no longer allowed.
