/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[derive(uniffi::Record)]
pub struct RecWithDefault {
    #[uniffi(default = 42)]
    pub n: u8,
    #[uniffi(default)]
    pub v: Vec<u32>,
}

#[derive(Default, uniffi::Enum)]
pub enum EnumWithDefault {
    #[default]
    DefaultVariant,
    OtherVariant {
        #[uniffi(default = "default")]
        a: String,
    },
}

#[uniffi::export(default(arg = "DEFAULT"))]
pub fn func_with_default(arg: String) -> String {
    arg
}

// Each of these is special inside a string literal in at least one of the foreign languages.
#[uniffi::export(default(
    arg = "C:\\temp\\new \"hi\" $arg ${arg} #{arg} #$0 \\(arg)\r\n\t\0\u{1b}é"
))]
pub fn func_with_escaped_default(arg: String) -> String {
    arg
}

#[derive(uniffi::Object, Default)]
pub struct InterfaceWithDefaults;

#[uniffi::export]
impl InterfaceWithDefaults {
    #[uniffi::constructor()]
    pub fn new() -> Self {
        Self
    }

    #[uniffi::method(default(arg = "DEFAULT"))]
    pub fn method_with_default(&self, arg: String) -> String {
        arg
    }
}
