#!/usr/bin/env bash
# build.sh OUT BASE PROTO: OUT/{base,proto}/src from the two commits with the probe as an example, and
# the builds base, proto, plain (the prototype with the non-Linux room), base-jcc32, proto-jcc32.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
root=$(git -C "$here" rev-parse --show-toplevel)
for p in "base $2" "proto $3"; do
  read -r name pin <<< "$p"
  [ -d "$out/$name/src" ] && continue
  mkdir -p "$out/$name"
  git -C "$root" archive "$pin" Cargo.toml Cargo.lock rust-toolchain.toml README.md src examples tests benches \
    | tar -x -C "$out/$name"
  cp "$here/probe.rs" "$out/$name/examples/probe.rs"
  [ "$name" = base ] || cp "$here/fuzz.rs" "$out/$name/examples/into_fuzz.rs"
  [ "$name" = base ] || cp "$here/../r3/pieces.rs" "$out/$name/examples/pieces.rs"
done
cargo --version > /dev/null
b() { (cd "$out/$1" && RUSTFLAGS="--check-cfg=cfg(proto) $3" cargo build -q --locked --release --target-dir "$out/target-$2" --example probe \
  && cp "$out/target-$2/release/examples/probe" "$out/$2"); }
J='-C llvm-args=-x86-branches-within-32B-boundaries'
b base base-bin "" &
b proto proto-bin "--cfg proto" &
wait -n; wait -n
b proto plain-bin "--cfg proto --cfg mibz2_plain_room" &
[ -n "${NO_JCC:-}" ] || { b base base-jcc32-bin "$J" & b proto proto-jcc32-bin "--cfg proto $J" & }
wait
rm -r "$out"/target-*

