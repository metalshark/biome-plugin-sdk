# Writing a plugin for two hosts

Start with the [working guest](../tests/guest/src/lib.rs) and its
[contract tests](../tests/guest/tests/contract.rs). The guest uses a toy
language where `thing` and `item` are interchangeable. Its string replacement
is safe only under that assumption. For a real language, use parser ranges
so fixes preserve comments, strings and unrelated tokens.

## Start with one rule

1. Copy [the guest](../tests/guest) without `target` or `Cargo.lock`.
   Rename the package and its test imports. Keep `cdylib` for Wasm and
   `rlib` for native tests. Copy [rust-toolchain.toml](../rust-toolchain.toml)
   into the new root, or run `rustup target add wasm32-unknown-unknown`
   with your own Rust toolchain.
2. Replace the SDK path in `Cargo.toml` with a published Git revision.
   Run this to print a dependency line pinned to the current SDK `main`:

   ```sh
   sdk=https://github.com/metalshark/biome-plugin-sdk
   git ls-remote --exit-code "$sdk" refs/heads/main |
     awk -v url="$sdk" '{printf "biome_plugin_sdk = { git = \"%s\", rev = \"%s\" }\n", url, $1}'
   ```

   After an SDK fix, update `rev`, refresh `Cargo.lock`
   with `cargo check` and retest the Wasm in both hosts. For protocol changes,
   update the host's `biome_plugin_types` pin to the same revision.

3. Change the name, version, configuration key and file extensions in
   `SyncPluginHandler`. Give the language its own ID in `lint_info`. Return
   a resolved configuration that serializes to an object. An empty struct
   with braces serializes to `{}`, while a unit struct gives `null`.
4. Start with formatting and one diagnostic. Use
   `biome_plugin_sdk::generate_plugin_code!(MyPlugin, MyPlugin::default(), Configuration);`.
   Add optional exports as you implement and test them.
5. Run `cargo test` and `cargo build --release --target wasm32-unknown-unknown`.
   Copy the built module into a disposable directory as `plugin.wasm`.

## Host compatibility

Build SDK plugins for `wasm32-unknown-unknown`. Switching to `wasm32-wasip1`
can produce a valid Wasm file without the SDK's plugin exports. Check for
`dprint_plugin_version_4` and `biome_plugin_version_1` in the final module.

For hosts that support Wasm SIMD, build with
`RUSTFLAGS="-C target-feature=+simd128"` to accelerate UTF-8 validation of
analysis inputs. The default build keeps scalar validation for portability.
Test the resulting module in every host you support.

The Biome fork's newer loader can also run legacy schema 3 formatters
(formatting only) and accepts selected `wasi_snapshot_preview1` imports.
These provide no access to host files, environment variables or networking.
A Wasm start section is allowed, but a command exporting `_start` without
`_initialize` is rejected. Older builds may reject these modules.

The fork defaults to 16 MiB of source text and a 256 MiB ceiling per SDK
instance, shared by linear memory and the Wasm GC heap. Only WASI modules
declaring at least 128 MiB of initial linear memory get the 1.5 GiB ceiling.
For `format` and `fix_all`, the fork rejects output larger than twice the
input byte length plus 1 MiB.

If embedded formatting returns `Ok(None)`, preserve the embedded text and
continue formatting the surrounding document.

## Match files and options across hosts

List every supported extension without its dot in `FileMatchingInfo`.
For example, the Apex plugin registers `cls`, `trigger`, `apex`, `soql` and
`sosl`. It uses `LintInfo::with_languages` to assign `soql` and `sosl` to
separate languages. The other three inherit the primary language ID, `apex`.
Use the same path-based parser selection for formatting, lint and debug trees.

Put both configs beside the module. These examples use the Apex plugin's
`config_key` and option. Substitute your own. For Biome, replace `<sha256>`
with the 64 hex digits from `shasum -a 256 plugin.wasm` after each rebuild.

**`dprint.json`**

```json
{"plugins": ["./plugin.wasm"], "apex": {"indentWidth": 2}, "incremental": false}
```

**`biome.json`** for a build with language plugin support

```json
{"plugins": [{"path": "./plugin.wasm", "checksum": "<sha256>", "options": {"indentWidth": 2}}]}
```

Try one fixture per extension. Run `biome format --write` then `dprint check`
on those files. Restore the originals, run `dprint fmt` then `biome format`,
and check that neither second pass requests changes. Use `biome lint` to
verify a known warning. Test that schema defaults match the resolved defaults.

### Try the example guest in Biome

For the unmodified guest, leave `options` out of `biome.json`.
Run the fork's CLI beside the configured module. The three lint commands
report one warning, skip it, then apply the safe fix that writes `item`.

```sh
printf 'thing\n' > example.sdk
biome lint --only=sdk/style/noThing example.sdk
biome lint --skip=sdk/style/noThing example.sdk
biome lint --write --only=sdk/style/noThing example.sdk
```

CLI selectors include the language ID. The handler receives `style/noThing`.
Set `RuleInfo::with_recommended(true)` for rules enabled by default and test
that an unfiltered request runs them. The handler implements rule selection.

## Decide what each request can change

| Request | Expected behaviour | Regression case |
| --- | --- | --- |
| Format | Return `Ok(None)` if unchanged or if a requested range is unsupported. | Format twice. Request only the first two bytes of a file missing its final newline. |
| Syntax | Report parse diagnostics with category `parse`. Keep `has_errors` true for a parse failure even if output is capped. | Send a syntax-only request for `! thing`. Expect no lint warning. |
| Lint | Filter categories, groups, rules and ranges before constructing actions. A skipped rule stays excluded even if its group is selected. | Select `style`, skip `style/noThing` and expect no warning or fix. |
| Fix | Respect the requested mode. The default is safe. Suppression mode inserts comments only in languages that support them. | Set `maxDiagnostics` to zero. Apply all eligible fixes, then check the remaining parse status. |
| Configuration | Use dprint diagnostics for dprint options. If exporting `config_issues`, return the structured path to each bad key. | Try an unknown key, then a valid configuration on the same instance. |

Biome rejects a plugin if it reports any dprint configuration diagnostic.
For a recoverable warning, return only a structured `ConfigIssue`. The
example rejects unknown keys in both hosts.

The fork defaults to 1,000 diagnostics per plugin request. The CLI flag
`--max-diagnostics=none` removes the display limit only. The SDK caps reported
diagnostics for lint, syntax and fixes while preserving `has_errors` and
fixed text even at zero. Biome sends `maxDiagnostics` even
for whole-file syntax checks. These use `syntax_diagnostics`, which forwards
the limit to `lint` by default. Ranges, filters, actions or fix options send
the original request straight to `lint`.

The example opts out of ranged fixes and suppression edits. It still returns
analysis for unchanged text. It does not implement editor actions.

### Count bytes in the right text

In `é thing`, the match occupies bytes `3..8`. The letter `é` takes two
UTF-8 bytes. Use parser byte offsets or `match_indices`. Validate endpoints
before slicing and use half-open intervals. After replacing `thing` with
`item`, every following byte moves left by one. Recompute diagnostics
against the returned text. Test that fixing it again produces `None`.

An empty `ranges` list selects the whole file. A single `p..p` represents a
cursor. The example includes tokens touching the cursor at either edge.
For nonempty selections it requires overlapping bytes. Test start, end and
adjacent positions, and use the same rule for diagnostics and actions.
Range selection is plugin policy. Edits always use half-open byte offsets.
Biome rejects the entire analysis if a range splits a UTF-8 character or
exceeds the text, or if edits in one action or diff overlap or are unsorted.
Use `quickFix`, `source`, `refactor`, `other` or a dotted subtype such as
`source.fixAll` for action kinds.

## Keep expensive work proportional to the request

- **Work skipped.** Exercise a narrow range on a file with many warnings.
  Check `actions` and the diagnostic budget before computing edits. Keep
  the reporting budget separate from fix eligibility. The example uses
  binary search for more than eight non-overlapping ranges, including adjacent
  ranges. For unordered selections it scans once and sorts a private copy
  only on a second lookup. Small or overlapping selections use a linear scan.
- **Work reused.** Validate rule options during configuration resolution.
  Reuse file-wide computations within a request. When caching across calls,
  include the text and effective options in the key. Test the same path
  with changed text and two different configurations.
- **Work bounded.** Check cancellation between expensive phases and fix
  passes. Bound recursion and input size for your parser. Stop when a pass
  makes no progress and cap the number of passes. Return a useful error
  for invalid input. A Wasm panic can terminate the host operation.

The [4GL benchmark](https://github.com/metalshark/dprint-plugin-4gl/blob/main/crates/dprint-plugin-4gl/tests/performance.rs)
uses increasing fixture sizes. Compare release builds on identical inputs.
Check text, diagnostic order, ranges and edits before comparing timings.
Record Wasm size and imports.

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
