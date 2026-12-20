#!/usr/bin/env bash
# From the repository root. Build the exact A1 library outside the checkout.
set -euo pipefail
src=$(dirname "$0")
parent=b607368cb83d9449b9428da01ed86b6e6b2c4481
out=target/lane
if ! git cat-file -e "$parent^{commit}" 2>/dev/null; then
    git fetch --no-tags --no-write-fetch-head origin "$parent"
fi
d=$out/$parent
mkdir -p "$d"
git archive "$parent" Cargo.toml Cargo.lock src examples tests benches | tar -C "$d" -xf -
rustc --version
cargo build --locked --release --lib --manifest-path "$d/Cargo.toml" \
  --target-dir "$d/target" --features par-fused,worker-kernel-stack,split-flatq,retained-ranks
lib=$d/target/release
compile() {
    rustc --edition 2021 -O -D warnings --extern "mibz2=$lib/libmibz2.rlib" \
        -L "dependency=$lib/deps" "$@"
}
compile "$src/audit.rs" -o "$out/audit"
