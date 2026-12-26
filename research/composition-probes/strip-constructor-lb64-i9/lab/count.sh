#!/usr/bin/env bash
# count.sh WORK ARM-LAYOUT CORPUS PART: Callgrind over every block's `plan` or `finish` (PART),
# one worker. Two runs, since two --toggle-collect patterns in one run lost the second.
set -euo pipefail
cd "$1"; mkdir -p cg
case $4 in
    plan) fn='*contiguous*Decoder*plan' ;;
    finish) fn='*contiguous*Buffer*finish' ;;
    *) exit 2 ;;
esac
out=cg/$2-$3-$4
rm -f "$out"
valgrind --tool=callgrind --callgrind-out-file="$out" --cache-sim=yes --branch-sim=yes \
    --I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64 --collect-atstart=no \
    --toggle-collect="$fn" "bin/$2-count" visit "$3.bz2" "$3.raw" > "$out.log" 2>&1
