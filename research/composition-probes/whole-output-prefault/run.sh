#!/bin/sh
# run.sh CORPUS REPS THREADS ROUNDS ARMS(comma) LEN CRC: fresh process per arm per round,
# arm order rotated by round; prints round, then the binary's line.
set -e
B=$(dirname "$0")/target/release/whole-output-prefault
c=$1; reps=$2; t=$3; rounds=$4; arms=$5; len=$6; crc=$7
n=$(echo "$arms" | tr ',' '\n' | wc -l)
r=0
while [ $r -lt $rounds ]; do
  j=0
  while [ $j -lt $n ]; do
    i=$(( (j + r) % n + 1 ))
    arm=$(echo "$arms" | cut -d, -f$i)
    printf '%s\t' "$r"; "$B" "$c" "$reps" "$t" "$arm" "$len" "$crc"
    j=$((j + 1))
  done
  r=$((r + 1))
done
