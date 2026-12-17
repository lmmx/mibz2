#!/usr/bin/env bash
# buildv3.sh DIR: x86-64-v3 baseline (AVX2, BMI2, FMA, LZCNT, MOVBE: the i9-10900K's level) builds
# of examples/x4, default and JCC-32B, into DIR/t-v3-def and DIR/t-v3-jcc. An ISA-ceiling oracle.
set -euo pipefail
cd "$1"
RUSTFLAGS="-Ctarget-cpu=x86-64-v3" cargo build -q --release --example x4 --target-dir t-v3-def
RUSTFLAGS="-Ctarget-cpu=x86-64-v3 -Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp" cargo build -q --release --example x4 --target-dir t-v3-jcc
