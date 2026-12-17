#!/usr/bin/env bash
# build.sh DIR: default and JCC-32B release builds of examples/x4 into DIR/t-def and DIR/t-jcc
set -euo pipefail
dir=$1
cd "$dir"
cargo build -q --release --example x4 --target-dir t-def
RUSTFLAGS="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp" cargo build -q --release --example x4 --target-dir t-jcc
ls -la t-def/release/examples/x4 t-jcc/release/examples/x4
