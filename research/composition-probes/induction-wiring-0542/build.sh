#!/usr/bin/env bash
# Run from this directory. All modifications go into scratch copies.
set -euo pipefail
here=$PWD
root=$(git rev-parse --show-toplevel)
base=139e39d32f452fc86df4fcc0b93f2b9b2301da32
dir=${1:?absolute scratch path}/$2-$3
mkdir -p "$dir"
git -C "$root" archive "$base" src Cargo.toml Cargo.lock rust-toolchain.toml examples tests benches README.md research/cost-map/recalibration | tar xf - -C "$dir"
cd "$dir"
case $2 in
  base) ;;
  count) python3 "$here/census.py" ;;
  *) git apply "$here/$2.patch" ;;
esac
flags=(-C opt-level=3 -C lto=fat -C codegen-units=1 -C debuginfo=line-tables-only)
case $3 in
  D) unset RUSTFLAGS ;;
  J) export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
     flags+=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp) ;;
  *) exit 1 ;;
esac
if [[ ${CLOCKS:-0} = 1 ]]; then python3 "$here/clocks.py"; fi
cargo rustc --locked --offline --release --lib --crate-type rlib
rustc --edition=2021 "${flags[@]}" --cfg recal_machine --extern mibz2=target/release/libmibz2.rlib research/cost-map/recalibration/driver.rs -o driver
