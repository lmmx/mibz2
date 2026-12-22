#!/usr/bin/env bash
# build.sh OUT PIN: the staged tree in OUT/src and its two builds, default and jcc32.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1 pin=$2
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
[ -d "$out/src" ] || python3 "$here/stage.py" "$out/src" "$pin"
cd "$out/src"
b() { cargo build -q --locked --release --target-dir "$out/$1" --example ab --example reuse_probe --example checks --example sequence_probe; }
b default
RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' b jcc32
sha256sum "$out"/{default,jcc32}/release/examples/{ab,reuse_probe}
