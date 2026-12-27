#!/usr/bin/env bash
# Called by run.sh --published. The caller owns both temporary olean trees.
set -euo pipefail
[[ $# == 2 ]] || { echo 'Use run.sh --published' >&2; exit 1; }
dir=$1
audit=$2
cd "$(dirname "$0")"
here=$PWD
cd "$(git rev-parse --show-toplevel)"
crc=64f260b81a161444820f1802925fd99bb52ee293
backend=41cb75bd7d8f63d2d8b937ee30c6f0a884a27f7c
frontend=3b112f47b49053dbc5f8f5ce4bb8f034e5c7f2e0
routes=3b48363b95d29ebe8f919c649c2fbd8a594a7aff
parallel=e52952eb1e1797b7f48c4639b8db3431db8af052
cells=2799b783390d6c1f68a1dd2d522e93f289b82487
interval=bcfe776e036a87fcffa8ce3f4ff48ddb54fd36a9
for pin in "$crc" "$cells" "$parallel" "$frontend" "$backend" "$routes" "$interval"; do
    git cat-file -e "$pin^{commit}" || { echo "Fetch $pin as in CHECKPOINTS.md" >&2; exit 1; }
done
out=${CARGO_TARGET_DIR:-target}/debug
out=$(realpath "$out")
rustc --edition=2021 --extern mibz2="$out/libmibz2.rlib" "$here/ranges.rs" -o "$dir/ranges"
PYTHONPATH="$here" python3 -B - "$dir/ranges" "$out/audit-probe" <<'PY'
from pathlib import Path
import re, subprocess, sys
from cases import block, stream, fixtures, first_stream, lib, rust
from model import bwt, unrle
for raw, expected in [(b'A'*5+b'\0', b'A'*69+b'\0'), (b'A'*4+b'B'*4+b'\0', b'A'*70+b'B'*3+b'\0')]:
    o = sorted(raw[i:]+raw[:i] for i in range(len(raw))).index(raw)
    data = stream(block(bwt(raw), o, expected))
    assert first_stream(data) == lib(data) == rust(sys.argv[2],"serial",data) == rust(sys.argv[2],"parallel",data) == expected == unrle(raw)
    print("overlapping quartet", raw.hex(), bwt(raw).hex(), o, len(expected))
rows = dict(fixtures())
samples = Path(sys.modules["cases"].__file__).with_name("RangeCheck.lean").read_text()
for name, term in [("bad-orig","badOrigin"),("bad-block","badCrc"),("bad-footer",None)]:
    if term:
        literal = samples.split(f"def {term} : List UInt8 := [")[1].split("]")[0]
        assert rows[name][:26] == bytes(map(int, re.findall(r"\d+",literal)))
    subprocess.run([sys.argv[1],name],input=rows[name],check=True)
for name in ["two","swapped-fold","late-bad","empty-input"]:
    data = b"" if name == "empty-input" else rows[name]
    subprocess.run([sys.argv[1],"read-"+name],input=data,check=True)
for name in ["empty-input","late","second","short","footer","level-1","level-2"]:
    data = b"" if name == "empty-input" else rows["late-bad" if name in ("late","second") else "single"]
    subprocess.run([sys.argv[1],name],input=data,check=True)
for data, name in [(rows["random-flag"][:15], "Randomised"), (stream(block(b"H",0,b"H"))[:20], "Truncated")]:
    assert first_stream(data) == "BZ(-7)"
    exact = subprocess.check_output([sys.argv[2],"recover"],input=data).decode().strip()
    assert exact == f"Some(0) Some(32) {name}"
    print(data.hex(), exact)
def blocks(bs):
    data = stream(*(block(bytes([b]),0,bytes([b])) for b in bs))
    assert lib(data) == first_stream(data) == rust(sys.argv[2],"serial",data) == rust(sys.argv[2],"parallel",data) == bs
    return data[-4:]
for k in (30,31):
    m = b'C' * k
    x,y = blocks(b'A'+m+b'B'), blocks(b'B'+m+b'A')
    print("combined", k+2, x.hex(), y.hex())
    assert (x == y) == (k == 31)
PY
cd research/lean-bwt
lake build Mathlib.Tactic Mathlib.Data.Nat.Bitwise Mathlib.Data.UInt Mathlib.Dynamics.PeriodicPts.Lemmas Mathlib.Algebra.Polynomial.Div Mathlib.Data.ZMod.Basic \
    Mathlib.Data.Finset.Basic Mathlib.Algebra.BigOperators.Group.Finset.Basic \
    Mathlib.Tactic.IntervalCases Mathlib.Tactic.Abel
export LEAN_PATH="$dir:$audit:$(lake env printenv LEAN_PATH)"
compile_checkpoint() {
    local rev=$1
    shift
    local m
    for m in "$@"; do
        mkdir -p "$dir/LeanBwt/$(dirname "$m")"
        echo "Checking $rev LeanBwt/$m"
        git show "$rev:research/lean-bwt/LeanBwt/$m.lean" > "$dir/LeanBwt/$m.lean"
        lean -DwarningAsError=true -R "$dir" -o "$dir/LeanBwt/$m.olean" "$dir/LeanBwt/$m.lean"
    done
}
compile_checkpoint "$crc" BackEnd/Crc32
compile_checkpoint "$cells" CellsLanes/{MultiLaneStitch,OpenLanes,CellsSlp,CoopAndDispatch} CellsLanes
compile_checkpoint "$parallel" Parallel/{MagicScan,SpeculativeRecovery,Placement,OrderedOutput,EndToEnd} Parallel
git diff --exit-code "$crc" "$backend" -- LeanBwt/BackEnd/{Error,Rle1,Crc32}.lean
compile_checkpoint "$backend" BackEnd/{BlockCompose,Stream,Tests} BackEnd
compile_checkpoint "$frontend" FrontEnd/{Errors,Bitstream,MtfRle2,Huffman,BlockFrontEnd}
compile_checkpoint "$routes" Routes/{Fallback,Segmented,OpenSubset,OpenEmitters,Dispatch} Routes
compile_checkpoint "$interval" Settlement/{Spiral,SwarQuartet,IntervalRle,PageSettlement} Settlement
checks=(CrcCheck CellsCheck ParallelCheck FrontCheck IntervalCheck RouteCheck SpiralCheck
        CursorCheck OracleCheck ReachCheck RealCheck StageCheck NestedCheck CodeCheck RangeCheck ReaderCheck MarkedCheck
        PlanCheck PayloadCheck)
for f in "${checks[@]}"; do
    lean -DwarningAsError=true -R "$here" -o "$dir/$f.olean" "$here/$f.lean"
done
python3 -B "$here/ledger.py" "$here/published.tsv" "$dir" BackendCheck "${checks[@]}"
# Exercise the composition on real item bits, including errors after good blocks.
cd "$(git rev-parse --show-toplevel)"
rustc --edition=2021 --extern mibz2="$out/libmibz2.rlib" "$here/observe.rs" -o "$dir/observe"
cd research/lean-bwt
python3 -B "$here/compare.py" "$dir/observe" > "$dir/comparison.tsv"
diff -u "$here/comparison.tsv" "$dir/comparison.tsv"
python3 -B "$here/compact.py" "$out/audit-routes" "$out/audit-probe" --lean
python3 -B "$here/tables.py" "$dir/observe" > "$dir/tables.tsv"
diff -u "$here/tables.tsv" "$dir/tables.tsv"
