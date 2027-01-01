#!/usr/bin/env bash
# Extra correctness checks on the exact standalone overlay. No measurements.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
dir="${S:?}/E1-test"
mkdir -p "$dir"
git archive 139e39d32f452fc86df4fcc0b93f2b9b2301da32 src Cargo.toml Cargo.lock rust-toolchain.toml tests examples benches README.md research/cost-map/recalibration | tar xf - -C "$dir"
cd "$dir"
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR
git apply --whitespace=error "$p/arms/E1.patch"
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
rustc -Vv
cargo check --lib --offline --locked --no-default-features
cargo check --lib --offline --locked --no-default-features --features front-ranks,par-fused
taskset -c 0-3 cargo test --offline --locked --lib -- open:: placed:: parallel:: --test-threads=4
MIBZ2_X4_CORPUS="$S/data/x4.bz2" MIBZ2_X4_EXPECT_PROGRAMS=932 taskset -c 0-3 cargo test --offline --locked --lib wikidata_x4_programs -- --ignored --nocapture
taskset -c 0-3 cargo test --offline --locked --test decode --test read_api --test reader_panic -- --test-threads=4
