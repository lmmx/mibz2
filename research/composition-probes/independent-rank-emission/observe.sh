#!/usr/bin/env bash
# Never mix these clocks with screen trials.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
dir=${S:?}/observer
mkdir -p "$dir" "$S/dump"
git archive 139e39d32f452fc86df4fcc0b93f2b9b2301da32 src Cargo.toml Cargo.lock rust-toolchain.toml tests examples benches README.md research/cost-map/recalibration | tar xf - -C "$dir"
cd "$dir"
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR
git apply --whitespace=error "$p/arms/E1.patch"
python3 -B "$p/observe.py" .
CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false \
    cargo rustc --offline --locked --lib --crate-type rlib
rustc --edition=2021 -C opt-level=1 -L dependency=target/debug/deps --extern mibz2=target/debug/libmibz2.rlib "$p/clock.rs" -o observer
DUMP="$S/dump" taskset -c 0-3 ./observer "$S/data/wiki.bz2" 4 whole "$S/data/wiki.raw" 2>dump.log
for cell in wiki h06 x4; do
    taskset -c 0-3 ./observer "$S/data/$cell.bz2" 4 whole "$S/data/$cell.raw" 2>"$p/evidence/E1-$cell.counts"
done
