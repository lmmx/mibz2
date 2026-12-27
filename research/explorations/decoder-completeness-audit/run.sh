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
cd research/lean-bwt
lake build LeanBwt
export LEAN_PATH="$scratch:$(lake env printenv LEAN_PATH)"
for f in Interfaces Cut Open Admission Slots; do
    lean -DwarningAsError=true -R "$here" -o "$scratch/$f.olean" "$here/$f.lean" | tee -a "$scratch/proofs"
done
probe=../composition-probes/decoder-algebra
for f in Decoder Laws Settlement Separation Synchronize Lanes GraphView Program Stream FlatPairs PaidPairs; do
    lean -DwarningAsError=true -R "$probe" -o "$scratch/$f.olean" "$probe/$f.lean"
done
lean -DwarningAsError=true -R "$here" -o "$scratch/SettlementBridge.olean" \
    "$here/SettlementBridge.lean" | tee -a "$scratch/proofs"
{
    printf '%s\n' 'import LeanBwt' 'import PaidPairs' 'import Open' 'import Admission' 'import Slots' 'import SettlementBridge'
    awk 'NR > 1 { print "#print axioms " $2 }' "$here/declarations.tsv"
} > "$scratch/Ledger.lean"
lean -DwarningAsError=true "$scratch/Ledger.lean" | tee "$scratch/ledger.log"
python3 - "$here/declarations.tsv" "$scratch/ledger.log" "$root" <<'PYTHON'
from pathlib import Path
import csv, re, sys
with open(sys.argv[1]) as f:
    entries = list(csv.DictReader(f, delimiter="\t"))
names = [d["declaration"] for d in entries]
for d in entries:
    path, index = d["source"].rsplit(":", 1)
    line = (Path(sys.argv[3]) / path).read_text().splitlines()[int(index)-1]
    if d["declaration"].split(".")[-1] not in line:
        raise SystemExit(f"Stale source location {d}")
log = Path(sys.argv[2]).read_text()
seen = []
for name, deps in re.findall(r"'([^']+)' (?:does not depend on any axioms|depends on axioms: \[([^\]]*)\])", log):
    seen.append(name)
    extra = set(deps.split(", ")) - {"", "propext", "Classical.choice", "Quot.sound"}
    if extra:
        raise SystemExit(f"{name}: unexpected proof dependencies {extra}")
if seen != names or len(set(names)) != len(names):
    raise SystemExit(f"Check ledger output and names: {set(names) ^ set(seen)}")
print(f"Checked {len(names)} declarations and their axiom dependencies")
PYTHON
if [[ ${1:-} == --published ]]; then
    cd "$root"
    "$here/backend.sh" --published "$scratch"
fi
