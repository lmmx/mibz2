#!/usr/bin/env bash
# bolt.sh DIR TRAIN_FILE TRAIN_REPEAT TAG: BOLT (instrumentation mode) of examples/x4 in DIR, for
# default codegen and JCC-32B, linked with --emit-relocs. Output: DIR/bolt-TAG-{def,jcc}.
set -euo pipefail
dir=$1; train=$2; rep=$3; tag=$4
JCC="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp"
cd "$dir"
for b in def jcc; do
  extra=""; [ $b = jcc ] && extra="$JCC"
  RUSTFLAGS="$extra -Clink-args=-Wl,--emit-relocs" cargo build -q --release --example x4 --target-dir t-rel-$b
  bin=t-rel-$b/release/examples/x4
  rm -f /tmp/bolt-$tag-$b.fdata*
  llvm-bolt-18 $bin -instrument -runtime-instrumentation-lib=llvm-18/lib/libbolt_rt_instr.a -instrumentation-file=/tmp/bolt-$tag-$b.fdata -o rel-$b.inst > /dev/null
  ./rel-$b.inst "$train" "$rep" 4 2 > /dev/null
  llvm-bolt-18 $bin -o bolt-$tag-$b -data=/tmp/bolt-$tag-$b.fdata -reorder-blocks=ext-tsp \
    -reorder-functions=cdsort -split-functions -split-all-cold -split-eh -dyno-stats 2> bolt-$tag-$b.log | tail -3
  cp $bin rel-$b
  ls -la bolt-$tag-$b
done
