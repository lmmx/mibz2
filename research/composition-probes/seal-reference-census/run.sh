#!/usr/bin/env bash
set -euo pipefail
src=$(dirname "$0")
flat=$src/../flat-pair-price
out=target/seal-reference
worker=90c711f875f14a39f96aa0f709f6cbe6b8cb3410
hill=31a59413c85186f56264b61d3a1120a9319de2d2
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $1" | sha256sum -c -
for pin in "$worker" "$hill"; do
    git cat-file -e "$pin^{commit}" 2>/dev/null || git fetch --no-tags origin "$pin"
done
mkdir -p "$out"
git archive "$worker" Cargo.toml Cargo.lock src examples tests benches | tar -C "$out" -xf -
git show "$hill:research/explorations/atlas-hill-climb-2026-12-20/kernels/src/bin/k_b4_hybrid.rs" > "$out/hill.rs"
python3 "$flat/instrument.py" "$out" "$out/hill.rs"
python3 "$src/patch.py" "$out"
export RUSTFLAGS="-C target-cpu=x86-64 -C target-feature=+avx2"
cargo build --manifest-path "$out/Cargo.toml" --locked --release --bin pair_price --features par-fused,worker-kernel-stack,retained-ranks
taskset -c 2 "$out/target/release/pair_price" "$1" verify > "$out/bands"
grep -v '^TRACE ' "$out/bands" | diff - "$flat/results/verified.tsv"
cargo build --manifest-path "$out/extra/Cargo.toml" --release
for bin in leaps nested; do
    "$out/extra/target/release/$bin" "$1" > "$out/$bin"
done
cmp "$out/census-233.json" research/explorations/big-leaps-2026-12-20/results/census-233.json
python3 "$src/summarize.py" "$out"
python3 "$src/price.py"
