#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
rustc --edition=2021 -O -C overflow-checks=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib census.rs -o "$root/target/census-subsets"
for mode in train test c00 c07; do
  input=$root/corpora/wikidata.bz2
  if [[ $mode == c* ]]; then input="${DISTINCT:?}/$mode.bin"; fi
  "$root/target/census-subsets" "$input" "$mode" subsets > "subset-$mode.csv"
done
