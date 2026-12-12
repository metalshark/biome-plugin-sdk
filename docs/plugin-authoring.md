# Writing a plugin for two hosts

Start with the [working guest](../tests/guest/src/lib.rs) and its
[contract tests](../tests/guest/tests/contract.rs). The guest uses a toy
language where `thing` and `item` are interchangeable. Its string replacement
is safe only under that assumption. For a real language, use parser ranges
so fixes preserve comments, strings and unrelated tokens.

## Start with one rule

1. Copy [the guest](../tests/guest) into a new project, excluding `target`
   and the local lockfile. Install the Wasm target with
   `rustup target add wasm32-unknown-unknown` in the new project.
   Rename the package and update the crate imports
   in the tests. Keep `cdylib` for Wasm and `rlib` for native tests.
2. In the copied manifest, replace the relative SDK dependency with a Git
   pin. This example uses the first standalone protocol revision. Match the
   revision used by your target host when changing protocol features.

   ```toml
   biome_plugin_sdk = { git = "https://github.com/metalshark/biome-plugin-sdk", rev = "8a129251296c229e5bd5cf9436a41f5a97e9d7cb" }
   ```

3. Change the name, version, configuration key and file extensions in
   `SyncPluginHandler`. Give the language its own ID in `lint_info`. Return
   a resolved configuration that serializes to an object. An empty struct
   with braces serializes to `{}`, while a unit struct gives `null`.
4. Implement formatting and a single diagnostic first. Start with
   `biome_plugin_sdk::generate_plugin_code!(MyPlugin, MyPlugin::default(), Configuration);`.
   Keep one export macro. Add a capability only when its method and a test
   are ready. Remove tests for capabilities you intentionally leave out.
5. Run `cargo test`, then `cargo build --release --target wasm32-unknown-unknown`
   in the new project. Put the resulting module next to a local
   `dprint.json` like the one below. Replace the filename and extension,
   run `dprint fmt` on a disposable fixture, inspect the output, then run
   `dprint check` to verify stability.

   ```json
   {
     "plugins": ["./sdk_guest.wasm"],
     "includes": ["*.sdk"],
     "incremental": false
   }
   ```

dprint exercises formatting. Test analysis through a Biome build with
language plugin support. The SDK repository's host test expects the
specific `.sdk` fixture and rules. Give your plugin its own host assertions.

## Decide what each request can change

| Request | Expected behaviour | Regression case |
| --- | --- | --- |
| Format | Return `Ok(None)` if unchanged or if a requested range is unsupported. | Format twice. Request only the first two bytes of a file missing its final newline. |
| Syntax | Report parse diagnostics with category `parse`. Keep `has_errors` true for a parse failure even if output is capped. | Send a syntax-only request for `! thing`. Expect no lint warning. |
| Lint | Filter categories, groups, rules and ranges before constructing actions. A skipped rule stays excluded even if its group is selected. | Select `style`, skip `style/noThing` and expect no warning or fix. |
| Fix | Respect the requested mode. The default is safe. Suppression mode inserts comments only in languages that support them. | Set `maxDiagnostics` to zero. Apply all eligible fixes, then check the remaining parse status. |
| Configuration | Use dprint diagnostics for dprint options. If exporting `config_issues`, return the structured path to each bad key. | Try an unknown key, then a valid configuration on the same instance. |

The SDK dispatches syntax-only calls to `syntax_diagnostics`, which receives
the input alone. Its default calls `lint` with a fresh syntax-only request.
The example opts out of ranged fixes and suppression edits. It still returns
analysis for unchanged text. It does not implement editor actions.

### Count bytes in the right text

In `é thing`, the match occupies bytes `3..8`. The letter `é` takes two
UTF-8 bytes. Use parser byte offsets or `match_indices`. Validate endpoints
before slicing and use half-open intervals. After replacing `thing` with
`item`, every following byte moves left by one. Recompute diagnostics
against the returned text. Test that fixing it again produces `None`.

## Keep expensive work proportional to the request

The [4GL plugin](https://github.com/metalshark/dprint-plugin-4gl) provides
a larger example. Its optimisations suggest three useful checks.

- **Work skipped.** Exercise a narrow range on a file with many warnings.
  Check `actions` and the diagnostic budget before computing edits. Keep
  the reporting budget separate from fix eligibility.
- **Work reused.** Validate rule options during configuration resolution.
  Reuse file-wide computations within a request. When caching across calls,
  include the text and effective options in the key. Test the same path
  with changed text and two different configurations.
- **Work bounded.** Check cancellation between expensive phases and fix
  passes. Bound recursion and input size for your parser. Stop when a pass
  makes no progress and cap the number of passes. Return a useful error
  for invalid input. A Wasm panic can terminate the host operation.

For a performance change, run identical release fixtures before and after
at increasing sizes. Include dense diagnostics, excluded ranges and
suppression actions. Compare text, diagnostic order, byte ranges and edits
before comparing timings. Record the Wasm size and imports. The 4GL
[benchmark](https://github.com/metalshark/dprint-plugin-4gl/blob/main/crates/dprint-plugin-4gl/tests/performance.rs)
shows how to measure scaling without a timing threshold in CI.

## Give an AI agent a concrete task

Include the input, expected result, excluded cases and tests in the request.
For example, this is a scoped task for the example plugin.

> Add a rule that reports trailing spaces in `.sdk` files. Start with a
> failing test using `é  \n` and verify the spaces occupy bytes `2..4`.
> Keep the newline and the accented character intact. A syntax-only request
> or a skipped rule must produce no warning from this rule. Leave formatting
> and fixes unchanged. Run the guest checks and show the actual diagnostic,
> test results and any host checks you couldn't run.

For a performance task, add the baseline revision, fixture sizes and the
output fields that must stay identical. A faster run that drops an action
or shifts an edit is a regression.
