#!/usr/bin/env bash
# Usage: build.sh path-to-control path-to-candidate unused-scratch-dir
set -euo pipefail
dir=$(cd "$(dirname "$0")" && pwd)
out=$3
mkdir -p "$out"
for a in control candidate; do
    tree=$1
    features=par-fused,worker-kernel-stack,split-flatq
    if [[ $a == candidate ]]; then
        tree=$2
        features=par-fused,worker-kernel-stack,width-queue
    fi
    cargo build --manifest-path "$tree/Cargo.toml" --target-dir "$out/$a" \
      --release --locked --lib --features "$features"
    rustc --edition=2021 -O "$dir/../../retained-rank-transfer/checks/verify.rs" \
      --extern "mibz2=$out/$a/release/libmibz2.rlib" -o "$out/verify-$a"
done
