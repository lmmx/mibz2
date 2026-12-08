#!/usr/bin/env bash
# Frozen physical i9 screen of the one-pass splice step against the four-lane chase
# (decoder-composition--splice-contraction-step; registration.md): one bundle back.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
here=research/composition-probes/splice-contraction-step
parent=target/splice-contraction-step
mkdir -p "$parent"
dir="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$dir"
exec 3>&1 4>&2
exec > >(tee -a "$dir/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  [[ -s "$dir/outcome.txt" ]] || echo "INCOMPLETE (exit $rc)" > "$dir/outcome.txt"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$dir" || rc=1
  exit "$rc"
}
trap finish EXIT
export CARGO_TARGET_DIR="$PWD/$parent/build"
{
  echo "pin: $(git rev-parse HEAD)"
  echo "date: $(date -u +%FT%TZ)"
  lscpu | grep -E 'Model name|^CPU\(s\)|L1d|L2|L3|MHz' || true
  rustc --version
  cat /sys/devices/system/cpu/cpu2/cpufreq/scaling_governor 2>/dev/null | sed 's/^/governor cpu2: /' || true
} > "$dir/env.txt"
cargo test --release --manifest-path "$here/Cargo.toml" 2>&1 | tail -6
cargo build --release --manifest-path "$here/Cargo.toml"
bin="$CARGO_TARGET_DIR/release/splice-contraction-step"
sha256sum "$here/src/lib.rs" "$here/src/main.rs" "$bin" >> "$dir/env.txt"
taskset -c 2 "$bin" > "$dir/run1.tsv"
taskset -c 2 "$bin" > "$dir/retry.tsv"
python3 "$here/summarise.py" "$dir/run1.tsv" "$dir/retry.tsv" > "$dir/summary.txt"
cat "$dir/summary.txt"
tail -1 "$dir/summary.txt" > "$dir/outcome.txt"
