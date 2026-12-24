#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
rustc --edition=2021 -C opt-level=3 -C debug-assertions=yes --cfg starts -A unused -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib startcounts.rs -o "$root/target/census-starts"
for mode in train test c00 c07; do
  input=$root/corpora/wikidata.bz2
  if [[ $mode == c* ]]; then input="${DISTINCT:?}/$mode.bin"; fi
  "$root/target/census-starts" "$input" "$mode" > "starts-$mode.csv"
done
