# Contributing to the Biome plugin SDK

Install Rust with rustup and run commands from the repository root.
[rust-toolchain.toml](rust-toolchain.toml) selects the compiler and
`wasm32-unknown-unknown` target. You can build and test the SDK without a
Biome checkout.

If you're building a language plugin, start with the
[plugin authoring guide](docs/plugin-authoring.md).

## Where to make a change

| Area | What to test |
| --- | --- |
| [Shared JSON types](crates/biome_plugin_types/src) | Preserve wire names and defaults. Test older payloads and JSON round trips. Keep this crate independent of dprint and the guest SDK. |
| [Guest SDK](crates/biome_plugin_sdk/src) | Keep dprint schema 4 and Biome lint v1 compatible. In the [state tests](crates/biome_plugin_sdk/src/state.tests.rs), follow a successful call with a failure and check for stale results. |
| [Example plugin](tests/guest/src/lib.rs) | Add [contract tests](tests/guest/tests/contract.rs) for language behaviour. The Biome fixture relies on the example's extension, rule names and debug output. |

For a bug fix, start with a test that reproduces the failure. For text edits,
include multibyte UTF-8 input and check that a second pass makes no changes.
For rule selection, include a skipped rule and check that it produces
neither a diagnostic nor a fix.

## Before opening a pull request

1. Run the [SDK checks](README.md#checking-the-sdk), including
   `bash scripts/check-guest.sh`. The example has its own Cargo workspace.
   Building it for Wasm exercises exports that native tests omit.
2. For export or protocol changes, [test the same module in both hosts](README.md#test-the-same-wasm-in-both-hosts).
   The Biome check needs a fork with language plugin support. Report any
   unavailable host or skipped fixture.
3. Update rustdoc, examples and advertised capabilities together. For
   performance changes, compare identical inputs and verify the output,
   diagnostic order, ranges and edits before reporting timings.

Target `main`. Describe the behaviour change, how to reproduce it and which
checks passed. If a protocol change needs coordinated host and guest updates,
identify the affected consumers and link the related changes.
