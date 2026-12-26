#!/bin/sh
# spi--check: price the fk2 arena guard (one compare + never-taken branch per emitted cell). Same 4 x1 TRAIN blocks,
# fk (inventor dfs2 + line split) vs fk2 (fk + per-emit `top + 2 > CAP` guard), unchecked builds, LL = 256 KiB.
set -e
C=$(cd "$(dirname "$0")/.." && pwd)
S=/tmp/claude-0/s/999598212557/scratchpad/spi-check/cg
mkdir -p $S $C/out/e1
for v in fk fk2; do
  valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    --cachegrind-out-file=$S/guard.$v.out $C/$v/target/unchecked/release/spi-check-$v full2 x1 , 1 1 1 0 37 73 90 \
    > $C/out/e1/guard.$v.stdout 2> $S/guard.$v.log &
done
wait
for v in fk fk2; do python3 $C/tools/cg_parse.py $S/guard.$v.out > $C/out/e1/guard.$v.json; done
echo done
