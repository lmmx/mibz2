#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
probe=research/composition-probes/mtf-permutation-chunks
# Run from recorded source commit 8a6d19989a1fe9e72a36e0eb142e6d24883d384f or verify source/input pins.
# Requires cargo + Rust 1.99.1, Python 3, taskset and the checked bench-data window.
# Create a fresh output directory; never overwrite archived measurements.
result_dir=${1:?new output directory required}
mkdir "$result_dir"
python3 "$probe/prepare_inputs.py" > "$result_dir/inputs.json"
cargo build --release --manifest-path "$probe/native/Cargo.toml"
"$probe/native/target/release/mtf-permutation-chunks" --exact > "$result_dir/exact.txt"
for build in native jcc; do
  binary="$probe/native/target/release/mtf-permutation-chunks"
  if [[ "$build" == jcc ]]; then
    CARGO_TARGET_DIR="$PWD/$probe/native/target/jcc" \
    RUSTFLAGS='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp' \
      cargo build --release --manifest-path "$probe/native/Cargo.toml"
    binary="$probe/native/target/jcc/release/mtf-permutation-chunks"
  fi
  for fixture in wikidata text constant random; do
    case "$fixture" in
      wikidata) input=windows/wikidata-20261019/w00.bin ;;
      *) input="target/mtf-native-inputs/$fixture.bz2" ;;
    esac
    taskset -c 0-3 "$binary" "$input" > "$result_dir/$build-$fixture.csv"
  done
done
