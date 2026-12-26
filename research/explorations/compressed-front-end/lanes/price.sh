#!/bin/bash
# Model cycles of the shipped stage, one lane, two and three on Wikidata's blocks 71, 73 and 75; about two minutes.
# Rows: 1 header and the rest (for the shipped stage its tables too), 6 the lookup loop, 7 the tables; two and three lanes: all their blocks together.
# The blocks before them are traced too, so that the simulator's caches and predictor are warm.
# price.sh [with-tables] : the second form with the fast table builder.
set -e
here=$(cd "$(dirname "$0")" && pwd); root=$(cd "$here/../../../.." && pwd)
sim=$root/target/cfe-sim/release; out=$root/target/cfe-lanes; w=$root/corpora/wikidata.bz2
export CARGO_TARGET_DIR=$out
[ "$1" = with-tables ] && export CARGO_TARGET_DIR=$out/whole
(cd "$here/$1" && cargo build --release --offline -j 2 2>/dev/null)
stage=$root/target/cfe-kern/release/stage; p=$CARGO_TARGET_DIR/release/price; t=$out/t; mkdir -p "$t"
row() { "$sim/trace" "$t/$1.t" "${@:2}" >/dev/null 2>&1; echo "$1"; "$sim/sim" "$t/$1.t" | grep "^region\|^     [167] " | cut -c1-66; rm "$t/$1.t"; }
[ -x "$stage" ] && row shipped-73 "$stage" "$w" 9 0 17354504 17723888
row one-73 "$p" one "$w" 9 0 17354504 17723888
row two-73-75 "$p" two "$w" 9 0 16934400 17354504 17723888 18109736
row three-71-73-75 "$p" three "$w" 9 0 16178616 16554344 16934400 17354504 17723888 18109736
