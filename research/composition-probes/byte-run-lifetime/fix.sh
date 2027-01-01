#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
work=$(realpath "$1")
dir=$(realpath "$2")
export RUSTFLAGS=''
for variant in TD RTD; do
    dest=$work/$variant
    mkdir "$dest"
    if [[ -d "$work/RD/target" ]]; then cp -a "$work/RD/target" "$dest/"; fi
    git -C ../../.. archive 139e39d32f452fc86df4fcc0b93f2b9b2301da32 src Cargo.toml Cargo.lock examples benches tests rust-toolchain.toml | tar xf - -C "$dest"
    git -C "$dest" apply "$PWD/reuse.patch"
    if [[ $variant == RTD ]]; then git -C "$dest" apply "$PWD/R.patch"; fi
    git -C "$dest" apply "$PWD/tail.patch"
    cp verify.rs "$dest/examples/verify.rs"
    (cd "$dest" && cargo build --locked --release --example verify)
    "$dest/target/release/examples/verify" "$work/data" wiki reverse half text random r4 r20 r255 giant c06 c07 > "$dir/verify-$variant.txt"
done
python3 tail.py "$work" TD RTD > "$dir/tail-fixed.txt"
