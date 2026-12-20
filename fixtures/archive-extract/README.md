# A test for component extraction from a static library

UniFFI reads component information from static libraries (`.a` archives) too.
It uses the archive's symbol index to find the members that hold metadata.
Some archives have an index that goblin can't read (BSD archives over 4 GiB use `__.SYMDEF_64`),
and some have none at all. Then UniFFI checks every object member instead.

This test builds an archive from a minimal piece of C code, with and without a symbol index,
and checks that extraction finds the metadata in both.

Note: This test needs `cc` and `ar`, so it only runs on Unix.

## Run the test

```sh
cargo test
```
