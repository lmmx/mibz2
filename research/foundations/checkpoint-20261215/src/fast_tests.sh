#!/bin/bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git -C "$1" archive 1978a841070407749ab7eeab43c9fc9c46dffaf5 src |tar xf - -C "$tmp"
patch --batch -p1 -d "$tmp" < "${2:-results/fast.patch}"
cat src/fast_check.rs >> "$tmp/src/open/endpoint/out_scratch_flat.rs"
cat > "$tmp/Cargo.toml" <<'EOF'
[package]
name = "mibz2"
edition = "2021"
version = "0.0.0"
[features]
default = ["out-scratch-flat"]
out-scratch-flat = []
[dev-dependencies]
bzip2 = { version = "=0.4.4", features = ["static"] }
EOF
RUSTFLAGS="-A unexpected_cfgs" cargo test --offline --release --manifest-path "$tmp/Cargo.toml" --lib -- --test-threads=2 --nocapture
