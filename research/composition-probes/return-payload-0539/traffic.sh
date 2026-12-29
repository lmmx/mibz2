#!/usr/bin/env bash
set -euo pipefail
# Single-worker full processes. Include input load, drop, startup and post-timer hash.
: "${W:?set W}"
arm=$1
dest=$2
ll=${3:-2097152}
ways=16
if ((ll == 262144)); then ways=4; fi
test ! -e "$dest.cg.gz"
valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL="$ll","$ways",64 --callgrind-out-file="$W/$arm.$ll.cg" "$W/$arm-direct" "$W/train.bz2" - 1 1 1 >"$dest.out" 2>"$dest.log"
gzip -nc "$W/$arm.$ll.cg" >"$dest.cg.gz"
grep -E '^events:|^summary:|^totals:' "$W/$arm.$ll.cg"
cat "$dest.out"
