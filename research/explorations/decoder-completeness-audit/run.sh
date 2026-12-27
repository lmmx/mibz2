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
# Keep external composition probes out of the user's Lean library.
mkdir -p "$root/target"
scratch=$(mktemp -d "$root/target/audit-lean.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
export LEAN_PATH="$scratch:$(lake env printenv LEAN_PATH)"
for f in Interfaces Cut Open; do
    lean -DwarningAsError=true -R "$here" -o "$scratch/$f.olean" "$here/$f.lean"
done
probe=../composition-probes/decoder-algebra
for f in Decoder Laws Settlement Separation Synchronize Lanes GraphView Program Stream FlatPairs PaidPairs; do
    lean -DwarningAsError=true -R "$probe" -o "$scratch/$f.olean" "$probe/$f.lean"
done
lean -DwarningAsError=true "$here/SettlementBridge.lean"
