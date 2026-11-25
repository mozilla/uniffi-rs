// Use a remote type that another crate declared
uniffi::use_remote_type!(remote_types::parsed::Host);

pub mod consumer {
    use remote_lib::Host;

    #[uniffi::export]
    pub fn parse_host(host: Host) -> Host {
        host
    }
}
