#!/usr/bin/env bash
# interleaved rounds of the provisioning arms; usage: run.sh BIN ROUNDS WORKERS > out
bin=$1; rounds=$2; w=$3
for r in $(seq 1 "$rounds"); do
  for a in "F 32" "P 32" "U 32" "U 128" "U 512"; do
    set -- $a
    echo "round $r $("$bin" "$1" "$w" "$2")"
  done
done
