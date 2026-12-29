#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/permutation-constructor-probes/radix-inline-wire
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
mkdir -p target
t=$(mktemp -d "$PWD/target/radix.XXXXXX")
git archive 95316690d987021a77f746ba2df6f3907a3f95d2 Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
touch "$t/probe-export"
python3 "$d/stage.py" "$t"
export CARGO_TARGET_DIR="$PWD/target/radix-build" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
for mode in default jcc32; do
    flags=()
    if [ "$mode" = jcc32 ]; then flags=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp); fi
    # Flags on the library only, where both wiring kernels live.
    (cd "$t"; cargo rustc --locked --release --lib -- "${flags[@]}")
    rustc -O --edition=2021 "$t/examples/probe.rs" --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" -L "dependency=$CARGO_TARGET_DIR/release/deps" -o "$t/probe"
    echo "Probe: $t/$mode.tsv" >&2
    taskset -c "${CPU:-2}" "$t/probe" corpora/wikidata.bz2 > "$t/$mode.tsv"
    test "$(wc -l < "$t/$mode.tsv")" -eq 233
done
echo "Raw results in $t"
