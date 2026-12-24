#!/usr/bin/env bash
# Run from anywhere in the same checkout. Only writes to a fresh export.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
here="$PWD/research/composition-probes/ordered-phrase-column"
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
mkdir -p target
work="$(mktemp -d "$PWD/target/zip.XXXXXXXX")"
pin=1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b
git archive "$pin" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$work"
case "${1:-A}" in
    A) kernel=zipper ;;
    B) kernel=direct ;;
    *) exit 2 ;;
esac
cp "$here/$kernel.rs" "$work/src/zipper.rs"
cat "$here/slot.rs" >> "$work/src/open.rs"
echo 'pub use open::PassProbe; pub mod zipper;' >> "$work/src/lib.rs"
echo 'impl Runs {pub fn phrase_counts(&self)->&[u32;256]{&self.counts}}' >> "$work/src/runs.rs"
echo "output $work"
export CARGO_TARGET_DIR="$PWD/target/ordered-phrase-bench"
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
for mode in default jcc32; do
    flags=()
    if [ "$mode" = jcc32 ]; then
        flags=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp)
    fi
    (cd "$work" && cargo rustc --locked --release --lib --features moonshot -- "${flags[@]}")
    rustc -O --edition=2021 "$here/time.rs" --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" \
        -L "dependency=$CARGO_TARGET_DIR/release/deps" -o "$work/probe"
    taskset -c "${CPU:-2}" "$work/probe" corpora/wikidata.bz2 "$kernel" >"$work/$mode.tsv"
    test "$(wc -l <"$work/$mode.tsv")" -eq 2797
done
