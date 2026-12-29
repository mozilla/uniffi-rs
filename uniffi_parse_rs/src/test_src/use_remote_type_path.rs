pub use use_remote_type_lib::Item;

pub type Alias = Item;
pub type UnparsedAlias = unparsed_crate::UnparsedItem;

pub mod remote {
    use unparsed_crate::UnparsedItem;
    use use_remote_type_lib::Item;

    #[uniffi::remote(Object)]
    pub struct Item;

    #[uniffi::remote(Object)]
    pub struct UnparsedItem;
}
