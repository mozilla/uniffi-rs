// Magic number for the Rust proxy to call using the same mechanism as every other method,
// to free the callback once it's dropped by Rust.
{{ config.isolation_override() }}private let IDX_CALLBACK_FREE: Int32 = 0
// Callback return codes
{{ config.isolation_override() }}private let UNIFFI_CALLBACK_SUCCESS: Int32 = 0
{{ config.isolation_override() }}private let UNIFFI_CALLBACK_ERROR: Int32 = 1
{{ config.isolation_override() }}private let UNIFFI_CALLBACK_UNEXPECTED_ERROR: Int32 = 2
