#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
cargo build --manifest-path "$root/Cargo.toml" --locked --release --features moonshot --lib
rustc --cfg edge --edition=2021 -C opt-level=3 -C target-cpu=native -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib edgepaid.rs -o "$root/target/measure-edge"
mkdir -p "$1"
for mode in train test c00 c07; do
  input=$root/corpora/wikidata.bz2
  if [[ $mode == c* ]]; then input="${DISTINCT:?}/$mode.bin"; fi
  taskset -c 1 "$root/target/measure-edge" "$input" "$mode" "$1/counts-$mode.csv" > "$1/$mode.csv" 2>"$1/$mode.log" || { cat "$1/$mode.log"; exit 1; }
  cat "$1/$mode.log"
done
