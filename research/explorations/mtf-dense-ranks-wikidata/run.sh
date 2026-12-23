#!/usr/bin/env bash
# run.sh PIN OUTDIR: stage 1 of PLAN.md. Builds the crate at PIN with harness.rs appended to its
# root (default features, as the shipped release profile: opt-level 3, fat LTO irrelevant for
# one crate, codegen-units 1) and runs the census and the front/decode timing on the VM.
set -euo pipefail
pin=$1; out=$2
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
dir=$(mktemp -d)
git -C "$root" archive "$pin" src | tar -xC "$dir"
cat "$here/harness.rs" >> "$dir/src/lib.rs"
python3 "$here/oracle.py" "$dir/src/runs.rs" "$dir/oracle.rs"
cat "$dir/oracle.rs" >> "$dir/src/runs.rs"
rustc --edition 2021 -Copt-level=3 -Ccodegen-units=1 \
  --cfg 'feature="out-scratch-flat"' -A warnings "$dir/src/lib.rs" -o "$dir/h"
mkdir -p "$out"
"$dir/h" census "$root"/corpora/wikidata.bz2 "$root"/corpora/text/text.bz2 > "$out/census.tsv"
for c in wikidata.bz2 text/text.bz2; do
  taskset -c 2 "$dir/h" time "$root/corpora/$c" 7 2>> "$out/exact.txt" > "$out/time-$(basename "$c" .bz2).tsv"
done
rustc --version > "$out/rustc.txt"; echo "$pin" > "$out/pin.txt"
