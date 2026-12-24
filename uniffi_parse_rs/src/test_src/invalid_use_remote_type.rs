pub mod types {
    #[derive(uniffi::Record)]
    pub struct NotRemote {}
}

// `NotRemote` is not a remote type, so this is an error
uniffi::use_remote_type!(crate::types::NotRemote);
