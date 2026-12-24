#!/usr/bin/env bash
# A separate pinned crate export per layout. Give the matched control
# exactly the same compiler, code generation flags and input queues.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/composition-probes/fenced-prefix-links
rev=c62ca639ea2f04778674b1b8b3c06f4d1f67ef05
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c -
mkdir -p target
t=$(mktemp -d "$PWD/target/fence-time.XXXXXX")
echo "$t"
git archive "$rev" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
touch "$t/probe-export"
case "$1" in
    vector) compiler=+nightly-2026-10-12; args=(--cfg vector) ;;
    scalar) compiler=+1.99.1; args=() ;;
    *) exit 1 ;;
esac
export CARGO_TARGET_DIR="$t/build" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
python3 -B "$d/stage.py" "$t" book paid
rustc "$compiler" --version --verbose
for mode in default jcc32; do
    flags=(-C target-cpu=skylake --cfg paid --check-cfg 'cfg(frozen)' --check-cfg 'cfg(paid)' --check-cfg 'cfg(vector)')
    if [[ "$mode" == jcc32 ]]; then
        flags+=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp)
    fi
    (cd "$t"; cargo "$compiler" rustc --locked --release --lib -- "${flags[@]}" "${args[@]}")
    meta=()
    # Nightly emits the metadata separately. Find the .rmeta next to
    # the hard-linked output for this exact alignment build.
    if [[ "$1" == vector ]]; then
        rlib=$(find "$CARGO_TARGET_DIR/release/build" -name libmibz2.rlib -samefile "$CARGO_TARGET_DIR/release/libmibz2.rlib" -print -quit)
        test -f "${rlib%.rlib}.rmeta"
        meta=(--extern "mibz2=${rlib%.rlib}.rmeta")
    fi
    rustc "$compiler" -O -C target-cpu=skylake --edition=2021 "$t/examples/probe.rs" "${meta[@]}" --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" -L "dependency=$CARGO_TARGET_DIR/release/deps" -o "$t/$mode"
    objdump -Cd "$t/$mode" > "$t/$mode.s"
    if [[ "$1" == vector ]]; then grep -q vpgatherdd "$t/$mode.s"; fi
    if [[ "${BUILD_ONLY:-0}" == 1 ]]; then continue; fi
    taskset -c "${CPU:-2}" "$t/$mode" corpora/wikidata.bz2 > "$t/$1-$mode.tsv"
    test "$(wc -l < "$t/$1-$mode.tsv")" -eq 233
done
