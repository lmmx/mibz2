#!/usr/bin/env bash
# build.sh OUT BASE POOL: OUT/{base,pool}/src from the two commits, and the probe from each: -bin, and
# with branches kept within 32 bytes, -jcc32-bin.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
root=$(git -C "$here" rev-parse --show-toplevel)
b() {
  mkdir -p "$out/$1"
  git -C "$root" archive "$2" Cargo.toml Cargo.lock rust-toolchain.toml README.md src examples tests benches | tar -x -C "$out/$1"
  cp "$here/probe.rs" "$out/$1/examples/lt_probe.rs"
  (cd "$out/$1" && cargo build -q --locked --release --target-dir "$out/target-$1" --example lt_probe)
  cp "$out/target-$1/release/examples/lt_probe" "$out/$1-bin"
  (cd "$out/$1" && RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries" \
    cargo build -q --locked --release --target-dir "$out/target-$1-jcc32" --example lt_probe)
  cp "$out/target-$1-jcc32/release/examples/lt_probe" "$out/$1-jcc32-bin"
  rm -r "$out/target-$1" "$out/target-$1-jcc32"
}
cargo --version > /dev/null
b base "$2" &
b pool "$3" &
wait -n
wait -n
