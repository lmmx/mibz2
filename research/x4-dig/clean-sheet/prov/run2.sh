#!/usr/bin/env bash
# run2.sh BIN ROUNDS WORKERS: interleaved F (4 KiB faults), H (THP, interleaved blocks), O (THP, owned 2 MiB spans)
bin=$1; rounds=$2; w=$3
for r in $(seq 1 "$rounds"); do for a in F H O; do echo "round $r $("$bin" "$a" "$w" 32)"; done; done
