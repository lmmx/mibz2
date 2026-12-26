#!/bin/sh
# par.sh SCRIPT IDFILE SSET OUT: run python3 SCRIPT over the ids in IDFILE with 3 workers, one output file per worker
# (writes to a shared offset can interleave), then concatenate into OUT.
cd "$(dirname "$0")"
s=$1; f=$2; set_=$3; out=$4
for j in 0 1 2; do
  ids=$(tr ' ' '\n' < "$f" | awk -v j=$j 'NF && (NR-1)%3==j' | tr '\n' ' ')
  SSET=$set_ python3 -B "$s" $ids > "$out.part$j" &
done
wait
cat "$out.part0" "$out.part1" "$out.part2" > "$out" && rm -f "$out.part0" "$out.part1" "$out.part2"
