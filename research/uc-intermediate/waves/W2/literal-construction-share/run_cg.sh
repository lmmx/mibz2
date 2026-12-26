#!/bin/sh
# E1: Cachegrind of the kernel phases over TRAIN at i9 geometry (I1/D1 32 KiB 8-way; LL = L2 256 KiB 4-way, then a
# 2 MiB 16-way ten-worker L3 share), branch simulation on. Inputs exported by export.py into $E (scratch, not kept).
# Two processes at a time (the l2 and l3 runs of one mode). Keeps only the per-function sums (cgsum.py).
cd "$(dirname "$0")"
E=${E:-${SCRATCH:-/tmp}/lcs-e1}
K=./kernel/target/release/lcs-kernel
ids=$(cat out/train_ids.txt)
CG="valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64"
for mode in ${MODES:-base pre2 pre3 ceil setup}; do
  $CG --LL=262144,4,64 --cachegrind-out-file=out/cg.l2.$mode.out $K $mode $E $ids > /dev/null 2> out/cg.l2.$mode.log &
  $CG --LL=2097152,16,64 --cachegrind-out-file=out/cg.l3.$mode.out $K $mode $E $ids > /dev/null 2> out/cg.l3.$mode.log
  wait
  for g in l2 l3; do python3 cgsum.py out/cg.$g.$mode.out > out/cg.$g.$mode.fn.json && rm out/cg.$g.$mode.out; done
done
