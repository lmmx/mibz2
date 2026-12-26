#!/bin/sh
# par.sh IDFILE SSET OUT [NPROC]: run c1.py over contiguous id chunks (keeps the previous-block stale model local)
cd "$(dirname "$0")"
f=$1; set_=$2; out=$3; np_=${4:-3}
total=$(wc -l < "$f")
per=$(( (total + np_ - 1) / np_ ))
j=0
while [ $j -lt $np_ ]; do
  ids=$(awk -v a=$((j*per)) -v b=$(((j+1)*per)) 'NR>a && NR<=b' "$f" | tr '\n' ' ')
  [ -n "$ids" ] && SSET=$set_ python3 -B c1.py $ids > "$out.part$j" &
  j=$((j+1))
done
wait
cat "$out".part* > "$out" && rm -f "$out".part*
