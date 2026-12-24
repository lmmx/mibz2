#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$1
ref=$2
out=$3
export LC_ALL=C
mkdir -p "$out"
# Both files contain exact independent reference bytes, checked *after*
# each call. The caller and each worker have no references to them.
test "$(wc -c < "$ref/wikidata.raw")" -eq 209700196
test "$(wc -c < "$ref/wikidata-distinct.raw")" -eq 2671200000
taskset -c 1-4 "$base/whole" ../../../corpora/wikidata.bz2 "$ref/wikidata.raw" 4 5 4 > "$out/primary.csv"
taskset -c 1-4 "$base/whole" "$ref/wikidata-distinct.bz2" "$ref/wikidata-distinct.raw" 1 1 4 > "$out/distinct.csv"
python3 freshprice.py "$out" > "$out/totals.txt"
cat "$out/totals.txt"
