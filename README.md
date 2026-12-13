# Biome plugin SDK

Build one WebAssembly core module for dprint and a Biome build with language
plugin support. The SDK targets `wasm32-unknown-unknown` and exports dprint
schema 4 plus Biome lint v1. The lint extension adds no imports.
See [host compatibility](docs/plugin-authoring.md#host-compatibility) for WASI and legacy formatters.

## Try the example

With rustup installed, run this from the SDK root. The pinned toolchain
includes the Wasm target. No Biome checkout is needed.

```sh
bash scripts/check-guest.sh
```

This tests and lints the [example plugin](tests/guest/src/lib.rs), then
builds the Wasm module and prints its path and size. The guest lives in
a separate Cargo workspace so it can pin its own dprint version.

| Input | Formatting | Lint or fix |
| --- | --- | --- |
| `thing` | Appends a newline | Warns about `style/noThing`. A safe fix produces `item`. |
| `é thing` | Preserves the accented letter | Highlights bytes `3..8`. |
| `!bad` | Returns a formatting error | Reports a parse error at bytes `0..1`. |

**[Build your own plugin](docs/plugin-authoring.md)** · [Example tests](tests/guest/tests/contract.rs) · [Contributing](CONTRIBUTING.md) · [Agent checklist](AGENTS.md)

## Workspace

- [biome_plugin_types](crates/biome_plugin_types) defines the JSON protocol.
  Hosts can depend on it alone without pulling in dprint or the guest SDK.
  Enable its optional `schema` feature to derive JSON Schema definitions.
- [biome_plugin_sdk](crates/biome_plugin_sdk) implements the guest interface
  and re-exports the protocol as `biome_plugin_sdk::types`. Plugin authors
  can use `biome_plugin_sdk::types::LintRequest` without a separate types dependency.

Both crates live in this repository. For a Git dependency, use
`https://github.com/metalshark/biome-plugin-sdk` and pin the same Git revision
in the host and guest when updating the protocol.

## Checking the SDK

```sh
cargo fmt --all --check
cargo fmt --manifest-path tests/guest/Cargo.toml --check
cargo test --workspace
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
bash scripts/check-guest.sh
```

## Writing a plugin

Implement dprint's `SyncPluginHandler` and the SDK's
[`LintHandler`](crates/biome_plugin_sdk/src/lib.rs) on one type. Use the
SDK's export macro once. Biome discovers optional capabilities by export
name, so list only those you implement.

```rust
biome_plugin_sdk::generate_plugin_code!(MyPlugin, MyPlugin::default(), Configuration; fix_all);
```

For basic linting, omit `; fix_all`. Other capabilities are `debug_tree`,
`debug_formatter_ir` and `config_issues`. See the [authoring guide](docs/plugin-authoring.md)
for setup, multiple languages and testing the same module in both hosts.

The SDK supports `dprint-core` 0.78.0 through 0.80.6. Enable the SDK's
`formatting` feature when using `dprint-core`'s default features or enabling
its `formatting` feature explicitly. This keeps the fields of
`SyncFormatRequest` consistent. The example guest disables both.

The [guest manifest](tests/guest/Cargo.toml) uses `strip = "symbols"` to
reduce Wasm size. Omit it to keep function names in stack traces. Set release
options in the plugin workspace.

## Test the same Wasm in both hosts

Use the installed dprint CLI with `bash scripts/check-guest.sh --dprint`,
or run the pinned CLI with npm. For the Biome test, set `BIOME_DIR` to a
[Biome fork](https://github.com/metalshark/biome) checkout with language
plugin support. The flags can be combined.

```sh
npm exec --yes --package=dprint@0.66.1 -- bash scripts/check-guest.sh --dprint
BIOME_DIR=/path/to/biome bash scripts/check-guest.sh --biome
```

dprint checks formatted bytes, a stable second pass, invalid input and unknown options.
Biome checks the example's exports, rules, fixes, debug output and option
diagnostics. The script uses disposable dprint fixtures.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Missing `arena_pool` or an unexpected field | Run `cargo tree -e features -i dprint-core` in the plugin. Match the SDK's `formatting` feature to the resolved dprint features. |
| Native tests pass but the host sees no plugin | Build a `cdylib` for `wasm32-unknown-unknown`. The SDK emits no plugin exports for native or WASI targets. |
| Formatting works but a fix is unavailable | Check the host supports the lint extension, the macro lists `fix_all`, the handler implements it and the rule declares its fix kind. |
| A host test passes instantly | Check the selected test count and module path. The fork can skip absent guests. Use `--biome` to build the guest and fail on a skipped fixture. |

## CI

CI checks formatting, runs tests and Clippy across the workspace with
`dprint-core` 0.78.0, 0.79.0, 0.80.0 and 0.80.6, and exercises the guest built with
0.80.0 in dprint. The Biome integration check runs locally.

## Licence

Choose either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
The Wasm state implementation adapts code from
[dprint-core](LICENSE-dprint-core) under its MIT licence.
