#!/bin/bash
# Offline builds only. The destination must be new and outside the source tree.
set -euo pipefail
cd "$(dirname "$0")"
dest=$(realpath -m "$1")
shift
if [[ $# == 0 ]]; then set -- base ring coverage ring+coverage; fi
mkdir "$dest"
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS
export RUSTUP_TOOLCHAIN=1.99.1
rustc --version --verbose | tee "$dest/compiler"
for arm in "$@"; do
  python3 stage.py "$dest/$arm" "$arm" --perf
done
python3 identity.py "$dest"
python3 review.py "$dest"
for layout in default jcc32; do
  flags=''
  if [[ "$layout" == jcc32 ]]; then
    flags='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
  fi
  for arm in "$@"; do
    mkdir "$dest/$arm/$layout"
    ( cd "$dest/$arm"
      CARGO_TARGET_DIR="$dest/cargo-$layout" RUSTFLAGS="$flags" cargo build --release --locked --offline -j4 --example transfer --example transfer_audit
      cp "$dest/cargo-$layout/release/examples/"{transfer,transfer_audit} "$layout/"
      sha256sum "$layout/"{transfer,transfer_audit} > "$layout/SHA256SUMS"
    )
  done
done
