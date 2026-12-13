#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
w=${1:-3}
test "$w" -ge 1 && test "$w" -le 3
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic viewgrid.cpp -o "$d/viewgrid"
for v in 16 128 256; do
pids=()
f="$d/floor"
parts=()
log=()
for ((i=0;i<w;i++)); do
    "$d/viewgrid" ../../corpora/wikidata.bz2 "$i" "$w" "$v" >"$f/viewgrid$v.$i.tsv" 2>"$f/viewgrid$v.$i.log" &
    pids+=($!)
    parts+=("$f/viewgrid$v.$i.tsv")
    log+=("$f/viewgrid$v.$i.log")
done
for p in "${pids[@]}";do wait "$p";done
printf 'block\tgroup\tfirst\tlast\tinside\toutside\torders0\torders1\ttested0\ttested1\tmoves\ttwists\tindices\n' >"$f/viewgrid$v.tsv"
LC_ALL=C sort -k1,1n -k2,2n "${parts[@]}" >>"$f/viewgrid$v.tsv"
cat "${log[@]}" >viewgrid$v.log
gzip -cn9 "$f/viewgrid$v.tsv" >viewgrid$v.tsv.gz
done
