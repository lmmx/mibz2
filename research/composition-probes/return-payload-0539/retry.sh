#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
raw=$1
python3 "$D/retry.py" "$W" "$raw"
valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --callgrind-out-file="$W/retry.cg" "$W/displace" "$W/retry.bin" 1 2>"$raw/retry.log" |gzip -nc >"$raw/retry-check.csv.gz"
gzip -nc "$W/retry.cg" >"$raw/retry.cg.gz"
