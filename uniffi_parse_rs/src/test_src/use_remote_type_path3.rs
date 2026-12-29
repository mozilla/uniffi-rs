// This path leads to a type alias, through a renamed crate
use use_remote_type_path as renamed;

uniffi::use_remote_type!(renamed::Alias);
