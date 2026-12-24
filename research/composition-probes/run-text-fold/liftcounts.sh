#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
rustc --cfg lifting --edition=2021 -C opt-level=3 -C target-cpu=native -C overflow-checks=yes -A unused -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib liftcounts.rs -o "$root/target/census-lift"
"$root/target/census-lift" >lift-checks.txt
jobs=()
for mode in train test c00 c07; do
    input=$root/corpora/wikidata.bz2
    if [[ $mode == c* ]]; then input="${DISTINCT:?}/$mode.bin"; fi
    "$root/target/census-lift" "$input" "$mode" >"lift-$mode.csv" &
    jobs+=($!)
done
status=0
for id in "${jobs[@]}"; do wait "$id" || status=1; done
exit "$status"
