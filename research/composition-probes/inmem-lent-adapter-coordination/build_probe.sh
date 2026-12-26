#!/usr/bin/env bash
set -euo pipefail
# Build inmem_gap_probe from either a git commit or the working tree (`work`).
# Usage: build_probe.sh <label> <rev|work> [features] [extra_rustflags]
label=$1
rev=$2
features=${3:-default}
extra_flags=${4:-}

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
work="$root/target/inmem-probe/$label"
tree="$work/src"
mkdir -p "$work"
rm -rf "$tree"
mkdir -p "$tree"

if [[ "$rev" == "work" ]]; then
    cp "$root/Cargo.toml" "$root/Cargo.lock" "$root/README.md" "$root/rust-toolchain.toml" "$tree/"
    cp -r "$root/src" "$root/examples" "$root/benches" "$root/tests" "$tree/"
else
    git -C "$root" archive "$rev" Cargo.toml Cargo.lock README.md rust-toolchain.toml \
        src examples benches tests | tar -x -C "$tree"
fi

mkdir -p "$tree/src/bin"
cp "$here/probe.rs" "$tree/src/bin/inmem_gap_probe.rs"

unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_ENCODED_RUSTFLAGS
export RUSTFLAGS="$extra_flags"

feat_args=()
if [[ "$features" == "default" ]]; then
    feat_args=()
elif [[ "$features" == "no-default:"* ]]; then
    feat_args=(--no-default-features --features "${features#no-default:}")
else
    feat_args=(--features "$features")
fi

# Reuse a shared dependency build dir per feature label when safe; separate final bin per label.
(
    cd "$tree"
    RUSTUP_AUTO_INSTALL=0 cargo build --release --locked --target-dir "$work/build" \
        "${feat_args[@]}" --bin inmem_gap_probe >&2
)
exe="$work/build/release/inmem_gap_probe"
test -x "$exe"
sha256sum "$exe" > "$work/exe.sha256"
echo "$exe"
