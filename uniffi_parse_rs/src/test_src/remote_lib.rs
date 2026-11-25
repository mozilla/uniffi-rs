// A crate that doesn't use UniFFI, `remote_types` declares remote types for its items.

pub mod host {
    pub struct Host;
}

pub use host::Host;

pub type HostAlias = Host;

pub mod other {
    // Has the same name as `remote_lib::Host`, but it's a different item
    pub struct Host;
}

pub struct PortNumber(pub u16);

// Re-exported from another crate
pub use remote_lib2::Config;
