#!/bin/sh
# E1: Cachegrind at i9 geometry. usage: ./cg.sh BIN SSET "IDS" TAG
# For each mode M in setup pre ii iii and LL in 256K (i9 L2) and 2M (ten-worker L3 share), runs reps 1 and 3;
# the steady-state per-rep cost of a mode is (R3 - R1) / 2, and a stage's cost is mode minus pre (or pre minus setup).
BIN=$1; SSET=$2; IDS=$3; TAG=$4
D=${UC_DATA:-/tmp/claude-0/s/999598212557/scratchpad/uc/data}
mkdir -p cg
for LL in 262144,4,64 2097152,16,64; do
  for M in setup pre ii iii; do
    for R in 1 3; do
      f=cg/$TAG.$M.$(echo $LL | cut -d, -f1).r$R.out
      valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=$LL \
        --cachegrind-out-file=$f $BIN $M $D $SSET $IDS --reps $R > /dev/null 2>&1
    done
  done
done
