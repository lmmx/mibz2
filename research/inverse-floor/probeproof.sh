#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
w=${1:-3}
test "$w" -ge 1 && test "$w" -le 3
f="$d/floor"
gzip -cd probegrid.tsv.gz >"$f/probegrid.tsv"
g++ -std=c++20 -O3 -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic probeproof.cpp -o "$d/probeproof" -l:libbz2.so.1.0
pids=()
parts=()
log=()
hist=()
for ((i=0;i<w;i++)); do
    "$d/probeproof" ../../corpora/wikidata.bz2 "$f/probegrid.tsv" "$i" "$w" "$f/first.pack" "$f/pfreq.$i.tsv" >"$f/pp.$i.tsv" 2>"$f/pp.$i.log" &
    pids+=($!)
    parts+=("$f/pp.$i.tsv")
    log+=("$f/pp.$i.log")
    hist+=("$f/pfreq.$i.tsv")
done
for p in "${pids[@]}";do wait "$p";done
{
    printf 'block\tgroup\tlo\thi\tflips\tops\totherops\tequal'
    for name in out pool ops marks;do
        for v in common first 1 4 8 16 32 64 256 4096 4194304;do printf '\t%s_%s' "$name" "$v";done
    done
    printf '\n'
    LC_ALL=C sort -k1,1n -k2,2n "${parts[@]}"
} |gzip -cn9 >probeproof.tsv.gz
{
    printf 'block\tname\tsubset\tbytes\tsize\tcount\tchanged\tfrequency\n'
    LC_ALL=C sort -k1,1n -k2,2 -k3,3n -k5,5n -k7,7n "${hist[@]}"
} |gzip -cn9 >probefreq.tsv.gz
cat "${log[@]}" >probeproof.log
