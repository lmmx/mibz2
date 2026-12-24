#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
rustc --edition=2021 -C opt-level=3 -C debug-assertions=yes -A unused -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib peelcounts.rs -o "$root/target/census-peel"
"$root/target/census-peel" >peel-checks.txt
for mode in train test c00 c07; do
  input=$root/corpora/wikidata.bz2
  if [[ $mode == c* ]]; then input="${DISTINCT:?}/$mode.bin"; fi
  "$root/target/census-peel" "$input" "$mode" > "peel-$mode.csv"
done
