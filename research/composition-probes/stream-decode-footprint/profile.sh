#!/usr/bin/env bash
# Diagnostic only. No simulated elapsed time contributes to a decision.
set -euo pipefail
w=$1
shift
mkdir -p "$w/cg"
for arm in "$@"; do
    for key in wikidata text; do
        prefix="$w/cg/$arm-$key"
        valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes \
            --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --fair-sched=yes \
            --callgrind-out-file="$prefix.cg" --log-file="$prefix.log" \
            "$w/bin/$arm" child mibz2 10 "$w/corpus/$key.bz2" > "$prefix.json"
        grep '^totals:' "$prefix.cg"
        echo "$arm $key"
    done
done
