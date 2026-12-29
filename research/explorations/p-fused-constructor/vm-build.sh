#!/usr/bin/env bash
# vm-build.sh SCRATCH ARM ...
set -euo pipefail
dir=$(cd "$(dirname "$0")" && pwd)
w=$1
shift
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
mkdir -p "$w/bin"
for arm; do
    target=$w/vm-$arm
    cargo build --lib --release --locked --offline --manifest-path "$w/$arm/Cargo.toml" --target-dir "$target"
    rustc --edition 2021 -C opt-level=3 -C codegen-units=1 -C lto=fat -C debuginfo=line-tables-only \
        "$dir/vm.rs" --extern "mibz2=$target/release/libmibz2.rlib" -o "$w/bin/vm-$arm"
    sha256sum "$w/bin/vm-$arm"
done
