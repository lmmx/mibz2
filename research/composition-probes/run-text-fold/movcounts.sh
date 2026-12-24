#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
rustc --edition=2021 -C opt-level=3 -C target-cpu=native --cfg mov -A dead_code -A unused_imports -A unused_variables -A unused_assignments -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib movcounts.rs -o "$root/target/movcounts-check"
for mode in train test c00 c07; do
  input=$root/corpora/wikidata.bz2
  if [[ $mode == c* ]]; then input="${DISTINCT:?}/$mode.bin"; fi
  "$root/target/movcounts-check" "$input" "$mode" > "movcounts-$mode.csv"
done
