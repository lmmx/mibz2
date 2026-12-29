#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
w=$1
shift
out=$w/results/tables
for arm; do
    tree=$w/tables-$arm
    mkdir -p "$tree"
    cp "$here/tables.rs" "$w/$arm/src/joined/"{layout,tree,fast,quick}.rs "$tree/"
    rustc --edition 2021 --cfg test -C opt-level=3 -C codegen-units=1 "$tree/tables.rs" -o "$tree/run"
    for s in wikidata h06; do
        "$tree/run" audit "$out/$s.txt"
        valgrind -q --tool=callgrind --collect-atstart=no '--toggle-collect=*quick*Quick*build*' --branch-sim=yes --callgrind-out-file="$tree/cg" "$tree/run" count "$out/$s.txt"
        grep -E '^(events|summary):' "$tree/cg"
    done >"$out/$arm.txt"
    cat "$out/$arm.txt"
done
