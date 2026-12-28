#!/bin/bash
# several workers: a first look at every file, 5 runs; then 31 runs of what was above +5% by the median or the highest, and shipped against itself. usage: memn.sh WORKERS OVERLAP FILES
cd /home/user/mibz2; export BIN=$PWD/target/cfe-text/b/mem/bin; F=target/cfe-wt4/research/explorations/compressed-front-end/fused/memory; M=target/cfe-text/m
w=$1; slow=$2; shift 2; O=$M/over-$w-$slow; rm -f $O
echo "== $w workers, overlap $slow: first look"; OVER=$O SHOW=3 python3 $F/split.py ours $w 5 $slow "$@"
[ -s $O ] && for n in ours null; do echo "-- $n, 31 runs of those above"; SHOW=40 python3 $F/split.py $n $w 31 $slow $(cat $O); done
echo ended
