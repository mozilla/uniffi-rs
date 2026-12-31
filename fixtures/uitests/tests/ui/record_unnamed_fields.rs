fn main() {} /* empty main required by `trybuild` */

#[derive(uniffi::Record)]
pub struct TupleRecord(u32);

uniffi_macros::setup_scaffolding!();
