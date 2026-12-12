#!/usr/bin/env bash
# Run from any directory. Extra host checks are opt-in so a checkout needs only Rust.
set -euo pipefail
cd "$(dirname "$0")/.."
dprint=false
biome=false
for arg in "$@"; do
  case "$arg" in
    --dprint) dprint=true ;;
    --biome) biome=true ;;
    *) echo "Usage: $0 [--dprint] [--biome]" >&2; exit 2 ;;
  esac
done
if $dprint && ! command -v dprint >/dev/null; then
  echo "Missing dprint. Run npm exec --yes --package=dprint@0.66.1 -- bash scripts/check-guest.sh --dprint" >&2
  exit 2
fi
if $biome; then
  : "${BIOME_DIR:?Set BIOME_DIR to the Biome checkout with language plugin support}"
  if [[ ! -f "$BIOME_DIR/crates/biome_plugin_host/tests/guests.rs" ]]; then
    echo "No plugin host tests under $BIOME_DIR. Check the fork and branch." >&2
    exit 2
  fi
fi

manifest=tests/guest/Cargo.toml
cargo test --manifest-path "$manifest" --test contract
cargo clippy --manifest-path "$manifest" --all-targets -- -D warnings
target_dir=${CARGO_TARGET_DIR:-tests/guest/target}
RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-zstack-size=1048576" \
  cargo build --manifest-path "$manifest" --release --target wasm32-unknown-unknown --target-dir "$target_dir"
guest_dir=$(cd "$target_dir/wasm32-unknown-unknown/release" && pwd)
wasm="$guest_dir/sdk_guest.wasm"
if [[ ! -s "$wasm" ]]; then
  echo "Missing or empty guest at $wasm. Host tests can skip missing modules." >&2
  exit 1
fi
echo "Built $wasm ($(wc -c < "$wasm" | tr -d ' ') bytes)"

if $dprint; then
  (
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    cp "$wasm" "$tmp/"
    cd "$tmp"
    export DPRINT_CACHE_DIR="$tmp/cache"
    echo '{"incremental":false,"plugins":["./sdk_guest.wasm"],"includes":["*.sdk"]}' > dprint.json
    printf 'thing' > example.sdk
    dprint fmt
    printf 'thing\n' | cmp - example.sdk
    dprint check
    printf '!invalid\n' > example.sdk
    if dprint check > error.log 2>&1 || ! grep -Fq 'a line starts with' error.log; then
      cat error.log >&2
      echo "Expected the guest to reject a line starting with !" >&2
      exit 1
    fi
    printf 'thing\n' > example.sdk
    echo '{"plugins":["./sdk_guest.wasm"],"includes":["*.sdk"],"sdk":{"typo":true}}' > dprint.json
    if dprint check > error.log 2>&1 || ! grep -Fq 'typo' error.log; then
      cat error.log >&2
      echo "Expected dprint to report the unknown sdk option" >&2
      exit 1
    fi
    echo "dprint passed formatting, stability, error and configuration checks."
  )
fi
if $biome; then
  BIOME_PLUGIN_TEST_GUESTS="$guest_dir" cargo test --manifest-path "$BIOME_DIR/Cargo.toml" \
    -p biome_plugin_host --test guests sdk_guest_runs_every_capability -- --exact --nocapture |
    awk '{ print } /test result: ok. 1 passed/ { passed = 1 } END { exit !passed }'
fi
