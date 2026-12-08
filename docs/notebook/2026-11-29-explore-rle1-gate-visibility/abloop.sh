#!/bin/bash
# interleaved pinned 1T A/B/A' : base, head, base2 (A/A control); order rotated each round
S=$1; R=$2; OUT=$3; shift 3
: > $OUT
for r in $(seq 1 $R); do
  for c in "$@"; do
    case $((r % 3)) in 0) ord="base head base2";; 1) ord="head base2 base";; 2) ord="base2 base head";; esac
    for a in $ord; do
      w=$(taskset -c 1 $S/ab-$a child mibz2 1 $S/corp/$c.bz2 2>/dev/null | grep -o '"wall":[0-9.]*' | cut -d: -f2)
      echo "$r $c $a $w" >> $OUT
    done
  done
done
