#!/usr/bin/env bash
set -euo pipefail
p=research/composition-probes/span-admission
mkdir -p "$1"
git archive 2d115ea53b9035d9ac089b92d7780d069eb27fb2 Cargo.toml Cargo.lock rust-toolchain.toml README.md src examples tests benches | tar -xC "$1"
cat "$p/probe.rs" >> "$1/src/stream_composed.rs"
(cd "$1" && python3 -) < "$p/count_links.py"
cd "$1"
echo 'pub use stream_composed::span_probe;' >> src/lib.rs
echo 'fn main() { mibz2::span_probe(); }' > examples/span_probe.rs
sed -i '/^\[dependencies\]/a stats_alloc = "=0.1.10"' Cargo.toml
sed -i 's/crate-type = .*/crate-type = ["rlib"]/' Cargo.toml
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_LTO=false cargo build --release --example span_probe
