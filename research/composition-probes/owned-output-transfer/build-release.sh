#!/bin/bash
# Offline builds only. The destination must be new and outside the source tree.
set -euo pipefail
[[ $# == 1 ]] || { echo 'expected new build directory' >&2; exit 2; }
dest=$(realpath -m "$1")
cd "$(dirname "$0")"
set -- base ring coverage ring+coverage
mkdir "$dest"
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS RUSTC RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER
unset CARGO_BUILD_RUSTFLAGS CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS
for var in "${!CARGO_PROFILE_RELEASE_@}"; do unset "$var"; done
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
      # Each staged tree has the same Cargo package identity. Never reuse
      # an earlier arm's compiled artifacts, even if mtimes look fresh.
      export CARGO_TARGET_DIR="$dest/cargo-$arm-$layout"
      RUSTFLAGS="$flags" cargo build --release --locked --offline -j4 --example transfer --example transfer_audit
      cp "$CARGO_TARGET_DIR/release/examples/"{transfer,transfer_audit} "$layout/"
      sha256sum "$layout/"{transfer,transfer_audit} > "$layout/SHA256SUMS"
    )
  done
done
python3 identity.py "$dest" --built
