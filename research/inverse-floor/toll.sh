#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic toll.cpp -o ../../target/toll
pids=()
for t in 0 1 2 3;do
    ../../target/toll ../../corpora/wikidata.bz2 "$t" > "../../target/floor/toll-$t.tsv" 2>"../../target/floor/toll-$t.log" &
    pids+=($!)
done
for id in "${pids[@]}";do wait "$id";done
cat ../../target/floor/toll-?.{tsv,log} >/dev/null
cat ../../target/floor/toll-?.tsv > toll.tsv
cat ../../target/floor/toll-?.log > toll.log
