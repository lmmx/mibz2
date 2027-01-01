#!/bin/bash
# Run from any checkout of the evidence branch with the tag and inputs fetched.
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
W=$(realpath -m "$1")
shift
J='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
for variant in "$@"; do
    mkdir -p "$W/$variant"
    python3 "$P/export.py" "$W/$variant" "$variant"
    cp "$P/probe.rs" "$W/$variant/examples/c4probe.rs"
    features=()
    if [[ "$variant" == diagnostic || "$variant" == dose ]]; then features=(--features trace); fi
    for layout in D J; do
        flags=""
        if [[ $layout == J ]]; then flags=$J; fi
        (
          cd "$W/$variant"
          RUSTFLAGS="$flags" cargo +1.99.1 build --locked --release -j 2 \
              "${features[@]}" --example c4probe --target-dir "$W/$variant-$layout"
          sha256sum "$W/$variant-$layout/release/examples/c4probe"
        ) >"$W/$variant-$layout.log" 2>&1 &
        if [[ $layout == D ]]; then pid=$!; else second=$!; fi
    done
    wait "$pid"
    wait "$second"
done
