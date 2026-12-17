#!/usr/bin/env bash
# build.sh DIR: default and JCC-32B release builds of the x4dig example
set -euo pipefail
dir=$1
(cd "$dir" && cargo build -q --release --example x4dig --target-dir target/def)
(cd "$dir" && RUSTFLAGS="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp" cargo build -q --release --example x4dig --target-dir target/jcc)
ls -la "$dir"/target/{def,jcc}/release/examples/x4dig
