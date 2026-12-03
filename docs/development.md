# Development

## Checks

`cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo deny check`,
cargo-machete, actionlint and PSScriptAnalyzer all run in CI. Tests that need the game's DLLs are skipped unless
`GMODSHADE_GMOD_BIN` points at `GarrysMod/bin/win64`: `GMODSHADE_GMOD_BIN=... cargo test --test engine_binaries`.

## Lints

Clippy `all`, `pedantic`, `nursery`, `cargo` and rustc's `rust_2018_idioms`/`future_incompatible` are on, plus selected
restriction lints (unsafe documentation, `unwrap`/`expect`/`panic`/indexing). Disabled on purpose (see `Cargo.toml`):
`cast_*` (x86-64 only, fixed verified layouts), `missing_const_for_fn` (vtable entries), `redundant_pub_crate`
(conflicts with `unreachable_pub`). `tests_outside_test_module` and `multiple_unsafe_ops_per_block` are not enabled: the first flags integration tests, the second forces one `unsafe` block per engine call, which hides the single safety argument a group of related vtable calls shares (every block still needs its own `// SAFETY:` comment).

## Formatting

`rustfmt.toml` uses only options available on stable rustfmt. The pinned nightly toolchain is authoritative: stable rustfmt formats a few expressions differently, so run `cargo +nightly fmt`.

## Platform-independent code

`src/engine` analyses PE images from byte slices and compiles and tests on any host; everything that touches the game is
`cfg(windows)`. The maintainer's sandbox cannot install a Windows target, so that code was type-checked by compiling it
with `cfg(windows)` faked on Linux; CI on `windows-latest` is the real build.
