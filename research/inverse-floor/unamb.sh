#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
f=$d/floor
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror unamb.cpp -o "$d/unamb"
pids=()
for k in 0 1 2;do
    "$d/unamb" ../../corpora/wikidata.bz2 "$k" 3 >"$f/unique$k.tsv" 2>"$f/unique$k.log" &
    pids+=($!)
done
for p in "${pids[@]}";do wait "$p";done
{
printf 'block\tn\tanchor_width\tanchor_start\tmax_lcp\tunique\tvertices\tbranch\ttries\ttype\ta\tb\tchanged_text\tchanged_L\tsorts\n'
LC_ALL=C sort -k1,1n "$f"/unique{0,1,2}.tsv
} >unamb.tsv
cat "$f"/unique{0,1,2}.log >unamb.log
