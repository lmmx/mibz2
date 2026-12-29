#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$1
variant=${2:-screen}
python3 "$here/overlay.py" "$out/$variant" "$variant"
cd "$out/$variant"
for layout in default jcc; do
  (
    if [[ $layout == jcc ]]; then export RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
    CARGO_TARGET_DIR="$out/$variant-$layout" cargo build --locked -j2 --release --example seqprobe
  ) >"$out/$variant-$layout.log" 2>&1 &
  pids[$!]=$!
done
for p in "${pids[@]}"; do wait "$p"; done
