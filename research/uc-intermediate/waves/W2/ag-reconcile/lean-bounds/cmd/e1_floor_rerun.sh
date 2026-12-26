#!/bin/sh
# Reconcile re-run of the checkpoint's E1 floor probes (same geometry as the checkpoint's SYNTHESIS s3).
# Builds: CARGO_TARGET_DIR=/tmp/claude-0/s/999598212557/scratchpad/lb-floor-target cargo build --release --offline (in ../floor-probe)
set -e
T=/tmp/claude-0/s/999598212557/scratchpad/lb-floor-target/release
O=/tmp/claude-0/s/999598212557/scratchpad/lb-cg
DATA=/tmp/claude-0/s/999598212557/scratchpad/uc/data/x1
FILES=""
for i in $(seq 0 5 115); do FILES="$FILES $DATA/b$(printf %04d $i).L"; done
CG="valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64"
run() { $CG --cachegrind-out-file=$O/cg-l2-$2.out $T/$1 $2 $FILES > $O/run-$2.txt 2> $O/vg-$2.txt; }
run spi-floor-probe read & run spi-floor-probe scatter & wait
run spi-floor-probe seqrow & run spi-floor-probe sample & wait
run packed_probe u64 & run packed_probe single & wait
run packed_probe lfst
cat $O/run-*.txt
