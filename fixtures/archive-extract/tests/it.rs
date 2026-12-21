// Needs `cc` and `ar`
#![cfg(unix)]

use std::fs;

use tempfile::TempDir;
use xshell::{cmd, Shell};

type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

// The most minimal code equivalent to what UniFFI generates:
// A single custom type for a crate named `fixture` with a type name of `custom`.
static C_CODE: &str = r#"
unsigned char UNIFFI_META_FIXTURE_CUSTOM_TYPE_CUSTOM[18] = {
  15,
  7, 'f', 'i', 'x', 't', 'u', 'r', 'e',
  6, 'c', 'u', 's', 't', 'o', 'm',
  0, 0
};
"#;

// Builds a static library from `C_CODE`, passing `ar_flags` to `ar`.
fn build_archive(dir: &TempDir, ar_flags: &str) -> Result<Vec<u8>> {
    let code_path = dir.path().join("custom.c");
    fs::write(&code_path, C_CODE)?;
    let object_path = dir.path().join("custom.o");
    let archive_path = dir.path().join(format!("libcustom-{ar_flags}.a"));

    let sh = Shell::new()?;
    cmd!(sh, "cc -c -O2 -o {object_path} {code_path}").run()?;
    cmd!(sh, "ar {ar_flags} {archive_path} {object_path}").run()?;
    Ok(fs::read(archive_path)?)
}

#[test]
fn extraction_from_archive_with_symbol_index_works() -> Result<()> {
    let dir = TempDir::new()?;
    let archive = build_archive(&dir, "rcs")?;

    let metadata = uniffi_bindgen::macro_metadata::extract_from_bytes(&archive)?;
    assert_eq!(1, metadata.len());

    Ok(())
}

#[test]
fn extraction_from_archive_without_symbol_index_works() -> Result<()> {
    let dir = TempDir::new()?;
    // `S` leaves out the symbol index, which is what goblin sees for an index format it can't read.
    let archive = build_archive(&dir, "rcS")?;

    let metadata = uniffi_bindgen::macro_metadata::extract_from_bytes(&archive)?;
    assert_eq!(1, metadata.len());

    Ok(())
}
