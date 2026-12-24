#!/usr/bin/env bash
# The same graph, queue fragments, checked metadata and pins on both paths.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/composition-probes/implicit-first-link
rev=0b845988af982f1660138a36dc9152d2a9376f30
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c -
mkdir -p target
t=$(mktemp -d "$PWD/target/adjacent-time.XXXXXX")
echo "$t"
git archive "$rev" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
touch "$t/probe-export"
export CARGO_TARGET_DIR="$t/build" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
python3 -B "$d/stage.py" "$t" measures book paid
rustc +1.99.1 --version --verbose
for mode in default jcc32; do
    flags=(-C target-cpu=skylake --cfg paid --check-cfg 'cfg(frozen)' --check-cfg 'cfg(paid)')
    if [[ "$mode" == jcc32 ]]; then
        flags+=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp)
    fi
    (cd "$t"; cargo +1.99.1 rustc --locked --release --lib -- "${flags[@]}")
    rustc +1.99.1 -O -C target-cpu=skylake --edition=2021 "$t/examples/probe.rs" --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" -L "dependency=$CARGO_TARGET_DIR/release/deps" -o "$t/$mode"
    objdump -Cd "$t/$mode" > "$t/$mode.s"
    if [[ "${BUILD_ONLY:-0}" == 1 ]]; then continue; fi
    taskset -c "${CPU:-2}" "$t/$mode" corpora/wikidata.bz2 > "$t/$mode.tsv"
    test "$(wc -l < "$t/$mode.tsv")" -eq 233
done
