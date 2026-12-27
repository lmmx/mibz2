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
"$out/audit-probe" synthetic </dev/null
python3 -B "$here/prefixes.py" "$out/audit-probe" > "$scratch/prefixes.tsv"
diff -u "$here/prefixes.tsv" "$scratch/prefixes.tsv"
python3 -B "$here/model.py" "$out/audit-probe"
if [[ ${1:-} != --published ]]; then
    python3 -B "$here/compact.py" "$out/audit-routes" "$out/audit-probe"
fi
python3 -B "$here/routes.py" "$out/audit-routes" "$out/audit-probe" | tee "$scratch/routes.tsv"
diff -u "$here/routes.tsv" "$scratch/routes.tsv"
python3 -B "$here/images.py" "$out/audit-routes" "$out/audit-probe" > "$scratch/images.tsv"
diff -u "$here/images.tsv" "$scratch/images.tsv"
cd research/lean-bwt
lake build LeanBwt
export LEAN_PATH="$scratch:$(lake env printenv LEAN_PATH)"
for f in Interfaces Image Cycles Cut Open Admission Slots Scatter GapLabel PieceOrder Labelled LabelWF Ends; do
    lean -DwarningAsError=true -R "$here" -o "$scratch/$f.olean" "$here/$f.lean" | tee -a "$scratch/proofs"
done
probe=../composition-probes/decoder-algebra
for f in Decoder Laws Settlement Separation Synchronize Lanes GraphView Program Stream FlatPairs PaidPairs; do
    lean -DwarningAsError=true -R "$probe" -o "$scratch/$f.olean" "$probe/$f.lean"
done
for f in SettlementBridge Marked Mirror; do
    lean -DwarningAsError=true -R "$here" -o "$scratch/$f.olean" "$here/$f.lean" | tee -a "$scratch/proofs"
done
python3 -B "$here/ledger.py" "$here/declarations.tsv" "$root" \
    LeanBwt PaidPairs Open Admission GapLabel Marked Cycles Mirror
if [[ ${1:-} == --published ]]; then
    cd "$root"
    "$here/backend.sh" --published "$scratch"
fi
