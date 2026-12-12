# Biome plugin SDK

Build one WebAssembly plugin that formats files in dprint and adds linting
to a Biome build with language plugin support. The SDK exports the dprint
schema 4 interface and version 1 of the Biome lint extension. The extension
adds no imports, so dprint can ignore the extra exports.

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

## Getting started

Building and testing the workspace requires only this checkout.
With rustup installed, run these commands from the SDK root. The pinned
toolchain includes the Wasm target.

```sh
cargo test
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all --check
cargo fmt --manifest-path tests/guest/Cargo.toml --check
```

## Writing a plugin

The [example guest](tests/guest/src/lib.rs) formats `.sdk` files, reports
`thing` and fixes it to `item`. Its [manifest](tests/guest/Cargo.toml) shows
the dependencies and release settings. Adjust the relative paths if you
copy it into a new project.

1. Implement dprint's `SyncPluginHandler` for formatting and configuration.
   The resolved configuration must serialize to a JSON object.
2. Implement [`LintHandler`](crates/biome_plugin_sdk/src/lib.rs) on the same type. Supply `lint_info`
   and `lint`, then implement any optional capabilities you want to advertise.
3. Replace dprint's export macro with the SDK macro. For example, a plugin
   that also implements `fix_all` would use the following invocation.

```rust
biome_plugin_sdk::generate_plugin_code!(MyPlugin, MyPlugin::default(), Configuration; fix_all);
```

Omit the semicolon and capability list for basic linting. The optional
capabilities are `fix_all`, `debug_tree`, `debug_formatter_ir` and
`config_issues`. Biome detects them by export name.

The SDK supports `dprint-core` 0.78.0 through 0.80.6. Enable the SDK's
`formatting` feature when using `dprint-core`'s default features or enabling
its `formatting` feature explicitly. This keeps the fields of
`SyncFormatRequest` consistent. The example guest disables both.

For smaller release builds, set `strip = "symbols"` in the plugin workspace's
`[profile.release]`, as the example guest does. This removes function names
from Wasm stack traces. Omit it when debugging. Cargo uses the consuming
workspace's profiles, so the SDK cannot set this for other plugins.

## Testing the Wasm exports

The export macro only generates code for `wasm32-unknown-unknown`. Build
the guest separately from the SDK root.

```sh
RUSTFLAGS="-C link-arg=-zstack-size=1048576" \
  cargo build --release --target wasm32-unknown-unknown \
  --manifest-path tests/guest/Cargo.toml
```

Only the optional host integration test needs the [Biome fork](https://github.com/metalshark/biome).
Set `BIOME_DIR` to a checkout with language plugin support.

```sh
guest_dir="$PWD/tests/guest/target/wasm32-unknown-unknown/release"
test -s "$guest_dir/sdk_guest.wasm" && \
  BIOME_PLUGIN_TEST_GUESTS="$guest_dir" cargo test --manifest-path "$BIOME_DIR/Cargo.toml" \
  -p biome_plugin_host --test guests sdk_guest_runs_every_capability -- --exact
```

The file check matters because the host skips missing guests. If you set
`CARGO_TARGET_DIR`, adjust `guest_dir` to match.

## CI

CI checks formatting, runs tests and Clippy across the workspace with
`dprint-core` 0.78.0, 0.80.0 and 0.80.6, and builds the Wasm guest using
its pinned version (0.80.0).

## Licence

Choose either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
The Wasm state implementation adapts code from
[dprint-core](LICENSE-dprint-core) under its MIT licence.
