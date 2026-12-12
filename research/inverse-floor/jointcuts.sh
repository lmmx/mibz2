#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 jointcuts.cpp -o "$d/jointcuts"
for i in 1 2 3;do
    "$d/jointcuts" ../../corpora/wikidata.bz2 "$i" >"$d/jointcuts.$i.tsv" 2>"$d/jointcuts.$i.log" &
    pids[$i]=$!
done
for i in 1 2 3;do wait "${pids[$i]}";done
{ head -1 "$d/jointcuts.1.tsv";(for i in 1 2 3;do tail -n +2 "$d/jointcuts.$i.tsv";done)|sort -n -k1,1 -k2,2; } >jointcuts.tsv
cat "$d"/jointcuts.{1,2,3}.log >jointcuts.log
