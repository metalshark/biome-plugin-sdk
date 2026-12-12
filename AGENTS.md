# Working on the Biome plugin SDK

Read the [authoring guide](docs/plugin-authoring.md) for request semantics
and the [example tests](tests/guest/tests/contract.rs) for expected outcomes.

## Choose the right crate

- `crates/biome_plugin_types` owns the JSON protocol shared with the host.
  Keep it independent of the guest SDK and dprint. Preserve existing wire
  names and defaults. Test old payloads and round trips for protocol changes.
- `crates/biome_plugin_sdk` owns the Wasm exports, shared buffer, configuration
  cache and result lifetimes. Keep dprint schema 4 compatible. Check a
  failing call after a successful one for stale diagnostics, text and errors.
- `tests/guest` is a standalone Cargo workspace and a public example. Use
  `biome_plugin_sdk::types` and keep language-specific policy here. Keep its
  file extension, rule names and debug output compatible with the host fixture.

## Before handing off

1. Add a regression test for the behaviour you change. For edits, include
   UTF-8 text and a second pass. For filtering, test an excluded rule.
2. Run the [workspace checks](README.md#checking-the-sdk) and
   `bash scripts/check-guest.sh`. Native workspace tests alone miss the
   guest and the export macro's Wasm expansion.
3. For export or protocol changes, run the relevant host checks in the
   README. Report which hosts ran and which were unavailable. A skipped
   host fixture gives no evidence of compatibility.
4. Keep examples, rustdoc and capability declarations aligned. For performance
   work, compare observable results on identical inputs before claiming a gain.
