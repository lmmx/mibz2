#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=$(cd ../../.. && pwd)
base=$1
export CARGO_MANIFEST_DIR=$root
deps=$root/target/release/deps
bzip=$(find "$deps" -maxdepth 1 -name 'libbzip2-*.rlib' |sort |head -1)
if test -z "$bzip"; then
 cargo build --release --locked --manifest-path "$root/Cargo.toml" --example cut
 bzip=$(find "$deps" -maxdepth 1 -name 'libbzip2-*.rlib' |sort |head -1)
fi
rustc --edition=2021 -C opt-level=3 -C codegen-units=1 -C lto=fat \
  --extern mibz2="$base/control/target/release/libmibz2.rlib" \
  --extern trial="$base/candidate/target/release/libmibz2.rlib" \
  --extern bzip2="$bzip" -L dependency="$deps" whole.rs -o "$base/whole"
