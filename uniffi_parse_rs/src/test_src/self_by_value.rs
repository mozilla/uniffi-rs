#[derive(uniffi::Record)]
pub struct Record {
    pub a: u32,
}

// Methods can't take `self` by value
#[uniffi::export]
impl Record {
    pub fn by_value(self) -> u32 {
        todo!();
    }
}
