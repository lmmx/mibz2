#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
rustc --cfg crossing --edition 2021 -O -C target-cpu=skylake --extern mibz2="$d/floor/libmibz2.rlib" sailpay.rs -o "$d/cross"
"$d/cross" ../../corpora/wikidata.bz2 /tmp/wiki.raw "${1:-15}" "$d/floor/"{sail.bin,pivot.bz2,pivot.raw} >cross.tsv 2>cross.log
