#!/usr/bin/env bash
# build.sh OUT BASE PROTO: OUT/{base,proto}/src from the two commits, and the builds base, proto and
# plain (the prototype with the memory of systems other than 64-bit Linux), each with the timing
# probe (-bin) and the one for memory limits (-bounded).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
root=$(git -C "$here" rev-parse --show-toplevel)
for p in "base $2" "proto $3"; do
  read -r name pin <<< "$p"
  mkdir -p "$out/$name"
  git -C "$root" archive "$pin" Cargo.toml Cargo.lock rust-toolchain.toml README.md src examples tests benches \
    | tar -x -C "$out/$name"
  cp "$here"/{probe,bounded}.rs "$out/$name/examples/"
  [ "$name" = base ] || cp "$here/../r4/fuzz.rs" "$out/$name/examples/into_fuzz.rs"
  [ "$name" = base ] || cp "$here/../r3/pieces.rs" "$out/$name/examples/pieces.rs"
done
cargo --version > /dev/null
b() { (cd "$out/$1" && RUSTFLAGS="--check-cfg=cfg(proto) $3" cargo build -q --locked --release --target-dir "$out/target-$2" --example probe --example bounded \
  && cp "$out/target-$2/release/examples/probe" "$out/$2-bin" && cp "$out/target-$2/release/examples/bounded" "$out/$2-bounded"); }
b base base "" &
b proto proto "--cfg proto" &
b proto plain "--cfg proto --cfg mibz2_plain_room" &
wait -n
wait -n
wait -n
rm -r "$out"/target-*
