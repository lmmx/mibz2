#!/usr/bin/env bash
# pgo.sh DIR TRAIN_FILE TRAIN_REPEAT TAG: LLVM IR PGO of examples/x4 in a staged tree DIR, for
# default codegen and JCC-32B. Training runs the same driver (W=4, 3 rounds) on TRAIN_FILE.
set -euo pipefail
dir=$1; train=$2; rep=$3; tag=$4
JCC="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp"
PD=$(ls -d ~/.rustup/toolchains/1.99.1-*/lib/rustlib/x86_64-unknown-linux-gnu/bin)/llvm-profdata
cd "$dir"
for b in def jcc; do
  extra=""; [ $b = jcc ] && extra="$JCC"
  prof=$PWD/prof-$tag-$b; rm -rf "$prof"; mkdir -p "$prof"
  RUSTFLAGS="$extra -Cprofile-generate=$prof" cargo build -q --release --example x4 --target-dir t-gen-$b
  t-gen-$b/release/examples/x4 "$train" "$rep" 4 3 > /dev/null
  "$PD" merge -o "$prof/merged.profdata" "$prof"/*.profraw
  RUSTFLAGS="$extra -Cprofile-use=$prof/merged.profdata" cargo build -q --release --example x4 --target-dir t-pgo-$tag-$b
  ls -la t-pgo-$tag-$b/release/examples/x4
done
