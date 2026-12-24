use std::ptr::NonNull;

fn main() {
    // Initializing vtables must happen in an `unsafe` block.
    uniffi_uniffi_uitests_tests_fn_init_callback_vtable_callback(NonNull::dangling());
}

#[uniffi::export(callback_interface)]
pub trait Callback {
    fn call(&self);
}

uniffi_macros::setup_scaffolding!();
