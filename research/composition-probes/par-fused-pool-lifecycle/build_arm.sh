#!/usr/bin/env bash
set -euo pipefail
# Build one probe arm in target/lifecycle-work/<arm> without mutating the checkout.
# Usage: ./build_arm.sh <arm> <features> [jcc32|default] [patch_file] [git_ref]
arm=$1
features=$2
align=${3:-default}
patch=${4:-}
ref=${5:-HEAD}

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
work="$root/target/lifecycle-work/$arm"
tree="$work/src"

rm -rf "$tree"
mkdir -p "$tree"
git -C "$root" archive "$ref" Cargo.toml Cargo.lock README.md rust-toolchain.toml src examples tests benches | tar -x -C "$tree"

if [[ -n "$patch" ]]; then
    patch -d "$tree" -p1 < "$patch"
fi

mkdir -p "$tree/src/bin"
cp "$here/probe.rs" "$tree/src/bin/lifecycle_probe.rs"

unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_ENCODED_RUSTFLAGS
export RUSTFLAGS=""
if [[ "$align" == "jcc32" ]]; then
    export RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries"
fi

# Reuse target/lifecycle-work/shared-build/<align> per-arm? Keep separate target dir per arm to avoid cross-contamination.
(
    cd "$tree"
    if [[ "$features" == "default" ]]; then
        RUSTUP_AUTO_INSTALL=0 cargo build --release --locked --target-dir "$work/build" --bin lifecycle_probe >&2
    else
        RUSTUP_AUTO_INSTALL=0 cargo build --release --locked --target-dir "$work/build" --no-default-features --features "$features" --bin lifecycle_probe >&2
    fi
)
exe="$work/build/release/lifecycle_probe"
test -x "$exe"
sha256sum "$exe" >&2
echo "$exe"
