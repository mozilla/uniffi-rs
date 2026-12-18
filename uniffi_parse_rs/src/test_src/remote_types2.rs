// Use a remote type that another crate declared
uniffi::use_remote_type!(remote_types::parsed::Host);

pub mod shared {
    use remote_lib::Shared;

    #[uniffi::remote(Object)]
    pub struct Shared;
}

// `remote_types` declares a remote type for this one, using the re-exported path
pub use error::CallbackError;

mod error {
    pub enum CallbackError {
        Unexpected { reason: String },
    }

    impl From<uniffi::UnexpectedUniFFICallbackError> for CallbackError {
        fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
            Self::Unexpected { reason: e.reason }
        }
    }
}

pub mod consumer {
    use remote_lib::Host;

    #[uniffi::export]
    pub fn parse_host(host: Host) -> Host {
        host
    }
}
