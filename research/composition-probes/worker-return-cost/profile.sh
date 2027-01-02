#!/bin/bash
set -eu
# Arguments: stock ab, corpus directory, output directory, layout
mkdir -p "$3"
for x in wikidata wikidata-h06; do
    f=$3/$4-$x
    valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --callgrind-out-file="$f.cg" "$1" child mibz2 10 "$2/$x.bz2" >"$f.json" 2>"$f.log"
done
