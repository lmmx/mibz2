#!/bin/bash
# many2.sh NAME FILE COUNTS EVERY FROM : as many.sh, with the arrangements that fetch the roots again after the front ran alone
R=/home/user/mibz2/target/cfe-wave3/rates; export VALGRIND_OPTS=--vex-guest-chase=no TMPDIR=$R/t
W=$R/build-sim2/release/weave
grep "^B" $3 | awk -v e=$4 -v f=$5 '{ if (NR > 1 && (NR - f) % e == 0 && $3 != 270) print $3, prev, $5; prev = $5 }' | while read n p b; do
  t=$R/t/$1-$n.t
  nice $R/build-sim/release/trace $t $R/base-parts $2 9 1 $p $b > /dev/null 2>$t.err || { echo "FAIL $n"; continue; }
  for m in "mode=0" "mode=0 oracle=1 flat=1" "mode=8 pf=64" "mode=5 h=1 s=1 pf=4" "mode=2 q=3" "mode=2 q=3 pf=64" "mode=2 q=3 pf=64 oracle=1" "mode=2 q=3 pf=64 oracle=1 flat=1" "mode=7 h=1 q=2 s=2 pf=1"; do
    nice $W $t $m | grep -E "SUM" | sed "s/^/$1 $n /"
  done
  rm -f $t $t.err
done
