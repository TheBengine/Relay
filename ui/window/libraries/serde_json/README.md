# serde_json 1.0.157, changed

The published crate from crates.io (MIT or Apache-2.0, `LICENSE-MIT` and `LICENSE-APACHE` beside this), without its
tests. `[patch.crates-io]` in `ui/window/Cargo.toml` puts it in place of the published one.

**Changed**, each place marked `Relay:` in the text: a struct is read from an object only. The published crate also
takes an array with the fields in order, and for that makes the reader of every struct a second time (about 1.5 MB in all).

- `src/de.rs`, `deserialize_struct` of `&mut Deserializer<R>`: the body is a call of `deserialize_map`.
- `src/value/de.rs`, `deserialize_struct` of `Value` and of `&Value`: the arm `Value::Array` is gone.

**To take a newer one**: download it (`cargo download` or `~/.cargo/registry/src/*/serde_json-<version>`), copy `src`,
`build.rs`, `Cargo.toml` and the licences over these, make the three changes again, write the version here and in
`libraries/README.md`, run `cargo update -p serde_json`, then `cargo test -p base -p host -p state`.
`python3 scripts/bytes.py` (see docs/MEASURES.md) shows whether it is as small as before.
