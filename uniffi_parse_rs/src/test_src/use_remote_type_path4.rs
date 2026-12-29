// This path leads to an alias for an item from a crate that wasn't parsed.
// The leading `::` means the crate, not the local module.
mod use_remote_type_path {}

uniffi::use_remote_type!(::use_remote_type_path::UnparsedAlias);
