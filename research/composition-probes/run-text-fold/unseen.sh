#!/bin/bash
# $1 holds December windows, $2 the pinned c00..c07 prefix chunks,
# $3 the pinned, locally rebuilt complete prefix corpus.
set -eu
cd "$(dirname "$0")"
root=../../..
data=$1
prefix=$2
distinct=$3
cargo build --manifest-path "$root/Cargo.toml" --release --locked --features moonshot --lib
rustc --edition=2021 -C opt-level=3 -C overflow-checks=yes -A unused -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib census.rs -o "$root/target/admission-lift"
rustc --cfg lifting --edition=2021 -C opt-level=3 -C overflow-checks=yes -A unused -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib liftcounts.rs -o "$root/target/census-lift"
mkdir -p blind
"$root/target/admission-lift" "$root/corpora/wikidata.bz2" all crc-only >blind/primary-crc.csv
"$root/target/admission-lift" "$distinct" all crc-only >blind/previous-crc.csv
for mode in e01 f{00..11} c{01..06}; do
  input=$data/whole/$mode.blocks.bz2
  scope=all
  if [[ $mode == c* ]]; then input=$prefix/$mode.bin; scope=large; fi
  "$root/target/admission-lift" "$input" "$scope" admission >"external-$mode.csv"
  "$root/target/census-lift" "$input" "$mode" fixed >"lift-$mode.csv"
done
