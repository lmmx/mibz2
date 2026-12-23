#!/usr/bin/env bash
# Run from repository root. Only the private archive in target/ is instrumented.
set -euo pipefail
src=$(dirname "$0")
out=target/flat-pair-price
parent=90c711f875f14a39f96aa0f709f6cbe6b8cb3410
hill=31a59413c85186f56264b61d3a1120a9319de2d2
for pin in "$parent" "$hill"; do
    if ! git cat-file -e "$pin^{commit}" 2>/dev/null; then
        git fetch --no-tags --no-write-fetch-head origin "$pin"
    fi
done
d=$out/$parent
mkdir -p "$d"
git archive "$parent" Cargo.toml Cargo.lock src examples tests benches | tar -C "$d" -xf -
git show "$hill:research/explorations/atlas-hill-climb-2026-12-20/kernels/src/bin/k_b4_hybrid.rs" > "$out/k_b4_hybrid.rs"
python3 "$src/instrument.py" "$d" "$out/k_b4_hybrid.rs"
rustc --version --verbose
[[ $(rustc --version) == 'rustc 1.99.1 '* ]]
unset CARGO_ENCODED_RUSTFLAGS
for build in default jcc32; do
    export RUSTFLAGS="-C target-cpu=x86-64 -C target-feature=+avx2"
    if [[ $build == jcc32 ]]; then
        RUSTFLAGS+=" -C llvm-args=-x86-branches-within-32B-boundaries"
    fi
    echo "$RUSTFLAGS" > "$out/$build.flags"
    cargo rustc --locked --release --manifest-path "$d/Cargo.toml" --bin pair_price \
        --target-dir "$out/$build" --features par-fused,worker-kernel-stack,retained-ranks \
        -- --emit=llvm-ir,link
    sha256sum "$out/$build/release/pair_price"
done
