#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
root=$(git rev-parse --show-toplevel)
cd "$root"
cargo build --locked --lib
out=${CARGO_TARGET_DIR:-target}/debug
rustc --edition=2021 --extern mibz2="$out/libmibz2.rlib" "$here/probe.rs" -o "$out/audit-probe"
python3 -B "$here/cases.py" "$out/audit-probe"
python3 -B "$here/model.py" "$out/audit-probe"
cd research/lean-bwt
lake build LeanBwt
lake env lean "$here/Interfaces.lean"
