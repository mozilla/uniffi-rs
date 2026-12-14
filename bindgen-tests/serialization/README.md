# Serialization tests

Tests for Swift's `Codable` conformance and Kotlin's `@Serializable` annotation.

These are in their own crate, instead of a module in `uniffi-bindgen-tests`, because they need their
own `uniffi.toml`. The shared crate's bindings are generated once for all its tests, so turning
`generate_serializable_annotation` on there would annotate types in every Kotlin test, and they
would all need the KotlinX Serialization JARs to compile.
