#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
w=${1:-3}
g++ -std=c++20 -O3 -Wall -Wextra -pedantic search96.cpp -o "$d/search96"
pids=()
for ((i=0;i<w;i++));do
    "$d/search96" ../../corpora/wikidata.bz2 "$w" "$i" >"$d/floor/ports.$i.tsv" 2>"$d/floor/ports.$i.log" &
    pids+=($!)
done
for p in "${pids[@]}";do wait "$p";done
{
    head -1 "$d/floor/ports.0.tsv"
    for ((i=0;i<w;i++));do tail -n+2 "$d/floor/ports.$i.tsv";done|LC_ALL=C sort -nk1
} >ports.tsv
test "$(wc -l <ports.tsv)" = 234
