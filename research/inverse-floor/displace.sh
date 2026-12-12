#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
rustc --test --cfg displace --edition 2021 -O -C target-cpu=skylake --extern mibz2="$d/floor/libmibz2.rlib" sailpay.rs -o "$d/displace-test"
"$d/displace-test" --nocapture >displace-test.log
rustc --cfg displace --edition 2021 -O -C target-cpu=skylake --extern mibz2="$d/floor/libmibz2.rlib" sailpay.rs -o "$d/displace"
"$d/displace" ../../corpora/wikidata.bz2 /tmp/wiki.raw "${1:-15}" "$d/floor/"{sail.bin,pivot.bz2,pivot.raw} >displace.tsv 2>displace.log
