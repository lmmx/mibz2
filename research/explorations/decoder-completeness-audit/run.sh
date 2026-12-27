#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
root=$(git rev-parse --show-toplevel)
cd "$root"
out=${CARGO_TARGET_DIR:-target}/debug
cargo build --locked --lib --features trace
rustc --edition=2021 --extern mibz2="$out/libmibz2.rlib" "$here/routes.rs" -o "$out/audit-routes"
cargo build --locked --lib
rustc --edition=2021 --extern mibz2="$out/libmibz2.rlib" "$here/probe.rs" -o "$out/audit-probe"
# Keep external composition probes out of the user's Lean library.
mkdir -p "$root/target"
scratch=$(mktemp -d "$root/target/audit-lean.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
python3 -B "$here/cases.py" "$out/audit-probe" | tee "$scratch/observed"
sed '/^nested block/,$d' "$scratch/observed" >"$scratch/results.tsv"
diff -u "$here/results.tsv" "$scratch/results.tsv"
python3 -B "$here/model.py" "$out/audit-probe"
python3 -B "$here/routes.py" "$out/audit-routes" "$out/audit-probe" | tee "$scratch/routes.tsv"
diff -u "$here/routes.tsv" "$scratch/routes.tsv"
cd research/lean-bwt
lake build LeanBwt
export LEAN_PATH="$scratch:$(lake env printenv LEAN_PATH)"
for f in Interfaces Cut Open Admission; do
    lean -DwarningAsError=true -R "$here" -o "$scratch/$f.olean" "$here/$f.lean" | tee -a "$scratch/proofs"
done
probe=../composition-probes/decoder-algebra
for f in Decoder Laws Settlement Separation Synchronize Lanes GraphView Program Stream FlatPairs PaidPairs; do
    lean -DwarningAsError=true -R "$probe" -o "$scratch/$f.olean" "$probe/$f.lean"
done
lean -DwarningAsError=true "$here/SettlementBridge.lean" | tee -a "$scratch/proofs"
if grep -E 'sorryAx|ofReduceBool|nativeDecide' "$scratch/proofs"; then
    exit 1
fi
