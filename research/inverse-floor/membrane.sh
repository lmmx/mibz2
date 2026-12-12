#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 membrane.cpp -o "$d/membrane"
for i in 1 2 3;do
    "$d/membrane" ../../corpora/wikidata.bz2 "$i" >"$d/mem.$i.tsv" 2>"$d/mem.$i.log" &
    pids[$i]=$!
done
"$d/membrane" ../../corpora/wikidata.bz2 0 >"$d/mem.0.tsv" 2>"$d/mem.0.log"
for i in 1 2 3;do wait "${pids[$i]}";done
{ cat "$d/mem.0.tsv";(for i in 1 2 3;do tail -n +2 "$d/mem.$i.tsv";done)|sort -n -k1,1 -k4,4 -k5,5; } >membrane.tsv
cat "$d"/mem.{0,1,2,3}.log >membrane.log
