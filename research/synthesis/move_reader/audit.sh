#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
d=${2:?fixtures}
for a in wide slim; do
    "$w"/${a}_check "$d"/wiki.bz2 verify "$w"/seen 2>"$w"/${a}.log
    cmp "$d"/gold "$w"/seen
    awk '!/^(move |tour |admit )/ {print;exit 1}' "$w"/${a}.log
    grep '^move ' "$w"/${a}.log|sort -k2n|awk '{n+=$3; r+=$4;m+=$6;print $2","$3","$4","$6}END{if(NR!=233||n!=209697662||r!=15141602||m!=209691304)exit 1}' > "$w"/${a}.csv
done
cmp "$w"/wide.csv "$w"/slim.csv
echo 'block_bit,rows,words,decoded_bytes'
cat "$w"/wide.csv
