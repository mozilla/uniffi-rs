pub use original::Item;

pub type Alias = Item;
pub type UnparsedAlias = unparsed_crate::UnparsedItem;

pub mod remote {
    use super::original::Item;
    use unparsed_crate::UnparsedItem;

    #[uniffi::remote(Object)]
    pub struct Item;

    #[uniffi::remote(Object)]
    pub struct UnparsedItem;
}

mod original {
    pub struct Item;
}
