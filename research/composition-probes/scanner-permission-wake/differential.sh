#!/usr/bin/env bash
# Local parity only. No timers or instrumentation in either submitted head.
set -euo pipefail
p=$(dirname "$0")
root=$1
name=$2
pin=$3
mkdir -p "$root/$name"
git archive "$pin" src | tar -xf - -C "$root/$name"
rustc --edition=2021 -O --crate-type=rlib --crate-name=mibz2 "$root/$name/src/lib.rs" -o "$root/lib$name.rlib"
rustc --edition=2021 -O --extern "mibz2=$root/lib$name.rlib" "$p/reader.rs" -o "$root/read-$name"
timeout 120s "$root/read-$name" "$root/cases" > "$root/$name.out"
python3 -B "$p/fixtures.py" corpora/wikidata.bz2 "$root" "$name"
