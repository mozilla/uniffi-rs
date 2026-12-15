pub type AnyhowError = anyhow::Error;
pub type LogLevel = log::Level;

#[uniffi::remote(Object)]
pub struct AnyhowError;

#[uniffi::remote(Enum)]
pub enum LogLevel {
    Error = 1,
    Warn = 2,
    Info = 3,
    Debug = 4,
    Trace = 5,
}

pub mod remote {
    use url::Url;

    #[uniffi::remote(Object)]
    pub struct Url;

    pub type Count = usize;

    uniffi::custom_type!(Count, u64, {
        remote,
        lower: |count| count as u64,
        try_lift: |value| Ok(value as usize),
    });

    use serde_json::Value;

    pub type Json = Value;

    uniffi::custom_type!(Json, String, {
        remote,
        lower: |json| json.to_string(),
        try_lift: |value| Ok(serde_json::from_str(&value)?),
    });
}

// Remote types for a crate that we parse in `test_remote_types_from_parsed_crates`
pub mod parsed {
    use remote_lib::{Config, Gated, Host, Shared};

    #[uniffi::remote(Object)]
    pub struct Host;

    #[uniffi::remote(Object)]
    pub struct Shared;

    #[uniffi::remote(Object)]
    pub struct Gated;

    use remote_lib::gated::GatedInModule;

    #[uniffi::remote(Object)]
    pub struct GatedInModule;

    #[uniffi::remote(Record)]
    pub struct Config {
        pub name: String,
    }

    // `remote_types2` uses UniFFI, but it doesn't export this one
    use remote_types2::CallbackError;

    #[uniffi::remote(Error)]
    pub enum CallbackError {
        Unexpected { reason: String },
    }

    pub type Port = remote_lib::PortNumber;

    uniffi::custom_type!(Port, u16, {
        remote,
        lower: |port| port.0,
        try_lift: |value| Ok(remote_lib::PortNumber(value)),
    });
}

pub mod consumer {
    // Refers to the remote type by the path of the original item
    use url::Url;
    // Paths through an imported crate or module work as well
    use serde_json as json;

    #[uniffi::export]
    pub fn parse_url(url: Url) -> Url {
        url
    }
}
