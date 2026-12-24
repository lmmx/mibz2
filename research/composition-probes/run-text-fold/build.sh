#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
cargo build --manifest-path "$root/Cargo.toml" --locked --release --features trace --lib
rustc --edition=2021 -O -C overflow-checks=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib census.rs -o "$root/target/census-crossing"
