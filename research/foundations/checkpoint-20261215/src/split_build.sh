#!/bin/bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
pin=1978a841070407749ab7eeab43c9fc9c46dffaf5
git -C "$1" archive "$pin" src |tar xf - -C "$tmp"
python3 -B "src/${3:-split_patch}.py" "$tmp"
rustc -V
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -C debuginfo=line-tables-only)
rustc "${flags[@]}" --crate-name mibz2 --crate-type rlib --cfg 'feature="out-scratch-flat"' "$tmp/src/lib.rs" -o "$tmp/libmibz2.rlib"
rustc "${flags[@]}" -C lto=fat src/split.rs --extern mibz2="$tmp/libmibz2.rlib" -o "$2"

