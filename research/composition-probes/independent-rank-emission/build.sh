#!/usr/bin/env bash
# Run from repository root. S is an absolute scratch directory outside this checkout.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
base=139e39d32f452fc86df4fcc0b93f2b9b2301da32
arm=$1
layout=$2
dir="${S:?absolute scratch path}/$arm-$layout"
mkdir -p "$dir"
git archive "$base" src Cargo.toml Cargo.lock rust-toolchain.toml tests examples benches README.md research/cost-map/recalibration | tar xf - -C "$dir"
cd "$dir"
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR
if [[ $arm != base ]]; then
    for part in ${arm//+/ }; do
        git apply --whitespace=error "$p/arms/$part.patch"
    done
fi
case "$layout" in
    D) ;;
    J) export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" ;;
    *) exit 2 ;;
esac
cp "$p/clock.rs" examples/rank_clock.rs
# Build only bitcode used by this driver. Avoid compiling the unrelated
# Python cdylib and dev dependencies afresh for every pair of prototypes.
cargo rustc --release --offline --locked --lib --crate-type rlib -- -C linker-plugin-lto
rustc --edition=2021 -C opt-level=3 -C codegen-units=1 -C lto=fat -C debuginfo=line-tables-only \
    ${RUSTFLAGS:-} --extern mibz2=target/release/libmibz2.rlib examples/rank_clock.rs -o clock
objdump -dC -Mintel clock > dis
sha256sum clock
