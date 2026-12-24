#!/bin/bash
set -eu
cd "$1/candidate"
export CARGO_TARGET_DIR="$1/test-build"
cargo test --locked --test decode --test corpus --test in_place -- --test-threads=2
