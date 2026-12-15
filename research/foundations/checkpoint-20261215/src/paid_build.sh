#!/bin/bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
pin=1978a841070407749ab7eeab43c9fc9c46dffaf5
git -C "$1" archive "$pin" src |tar xf - -C "$tmp"
rustc -V
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -C debuginfo=line-tables-only)
for lib in stock eager
do
    if [ "$lib" = eager ]; then
        patch --batch -p1 -d "$tmp" < "${3:-results/fast.patch}"
    fi
    rustc "${flags[@]}" --crate-name "$lib" --crate-type rlib --cfg 'feature="out-scratch-flat"' "$tmp/src/lib.rs" -o "$tmp/lib$lib.rlib"
done
rustc "${flags[@]}" -C lto=fat src/paid.rs --extern stock="$tmp/libstock.rlib" --extern eager="$tmp/libeager.rlib" -o "$2"
