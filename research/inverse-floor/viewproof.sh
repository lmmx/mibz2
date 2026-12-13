#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
f="$d/floor"
g++ -std=c++20 -O3 -mavx2 -mpclmul -mbmi2 -Wall -Wextra -Werror -pedantic viewproof.cpp -o "$d/viewproof" -l:libbz2.so.1.0
pids=()
for k in 16 128 256;do
    gzip -cd "viewgrid$k.tsv.gz" >"$f/viewgrid$k.tsv"
    "$d/viewproof" ../../corpora/wikidata.bz2 "$f/viewgrid$k.tsv" "$k" >"$f/vp$k.tsv" 2>"$f/vp$k.log" &
    pids+=($!)
done
for p in "${pids[@]}";do wait "$p";done
{
    printf 'k\tblock\tgroup\tlo\thi\tflips\tatoms\tdiffs\tfields'
    for name in out pool ops marks;do
        for v in common first 1 4 8 16 32 64 256 4096 4194304;do printf '\t%s_%s' "$name" "$v";done
    done
    printf '\n'
    cat "$f"/vp{16,128,256}.tsv
} |gzip -cn9 >viewproof.tsv.gz
cat "$f"/vp{16,128,256}.log >viewproof.log
