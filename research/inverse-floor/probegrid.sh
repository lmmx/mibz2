#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
w=${1:-3}
test "$w" -ge 1 && test "$w" -le 3
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic probegrid.cpp -o "$d/probegrid"
pids=()
f="$d/floor"
parts=()
log=()
for ((i=0;i<w;i++)); do
    "$d/probegrid" ../../corpora/wikidata.bz2 "$i" "$w" >"$f/probegrid.$i.tsv" 2>"$f/probegrid.$i.log" &
    pids+=($!)
    parts+=("$f/probegrid.$i.tsv")
    log+=("$f/probegrid.$i.log")
done
for p in "${pids[@]}";do wait "$p";done
printf 'block\tgroup\tfirst\tlast\tinside\toutside\torders0\torders1\ttested0\ttested1\tmoves\ttwists\tindices\n' >"$f/probegrid.tsv"
LC_ALL=C sort -k1,1n -k2,2n "${parts[@]}" >>"$f/probegrid.tsv"
cat "${log[@]}" >probegrid.log
gzip -cn9 "$f/probegrid.tsv" >probegrid.tsv.gz
