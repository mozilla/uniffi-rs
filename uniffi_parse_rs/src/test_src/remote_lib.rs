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

// Both `remote_types` and `remote_types2` declare a remote type for this one
pub struct Shared;

// Re-exported from another crate
pub use remote_lib2::Config;

// The tests don't enable this feature, so the parser can't find these items
#[cfg(feature = "gated")]
pub mod gated {
    pub struct Gated;
    pub struct GatedInModule;
    pub struct GatedOther;
}

#[cfg(feature = "gated")]
pub use gated::Gated;
