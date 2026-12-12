#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 hyper.cpp -o "$d/hyper"
for i in 1 2 3;do
    "$d/hyper" ../../corpora/wikidata.bz2 "$i" >"$d/hyp.$i.tsv" 2>"$d/hyp.$i.log" &
    pids[$i]=$!
done
for i in 1 2 3;do wait "${pids[$i]}";done
{ head -1 "$d/hyp.1.tsv";(for i in 1 2 3;do tail -n +2 "$d/hyp.$i.tsv";done)|sort -n -k1,1 -k2,2; } >hyper.tsv
cat "$d"/hyp.{1,2,3}.log >hyper.log
