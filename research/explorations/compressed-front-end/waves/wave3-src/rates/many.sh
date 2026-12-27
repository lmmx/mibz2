#!/bin/bash
# many.sh NAME FILE COUNTS EVERY FROM : a sample of the full blocks, each after the full one before it, priced in every arrangement
R=/home/user/mibz2/target/cfe-wave3/rates; export VALGRIND_OPTS=--vex-guest-chase=no TMPDIR=$R/t
W=$R/build-sim/release/weave
grep "^B" $3 | awk -v e=$4 -v f=$5 '{ if (NR > 1 && (NR - f) % e == 0 && $3 != 270) print $3, prev, $5; prev = $5 }' | while read n p b; do
  t=$R/t/$1-$n.t
  nice $R/build-sim/release/trace $t $R/base-parts $2 9 1 $p $b > /dev/null 2>$t.err || { echo "FAIL $n"; continue; }
  nice $W $t mode=0 | grep -E "^ +(2|6|10|11|12|1|7) |SUM" | sed "s/^/$1 $n /"
  for m in "mode=0 oracle=1 flat=1" "mode=8" "mode=1 h=2" "mode=1 defer=1 h=3 ahead=1000" "mode=5 h=2 s=1" "mode=5 h=2 s=1 oracle=1 flat=1" "mode=2 q=3" "mode=2 q=3 oracle=1 flat=1" "mode=2 q=3 ahead=0" "mode=2 q=2" "mode=2 q=4" "mode=7 h=1 q=2 s=2" "mode=7 h=1 q=2 s=2 oracle=1 flat=1"; do
    nice $W $t $m | grep -E "SUM" | sed "s/^/$1 $n /"
  done
  rm -f $t $t.err
done
