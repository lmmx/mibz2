#!/usr/bin/env bash
# Replay after run.sh. Extract fixed objects to a temporary module tree.
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
root=$(git rev-parse --show-toplevel)
cd "$root"
pin=5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3
base=b1ae85b5fc506e857441ca9871f6a59bf9b482ae
git cat-file -e "$pin^{commit}" || { echo "Fetch the pinned checkpoint listed in CHECKPOINTS.md" >&2; exit 1; }
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
# Expand is crate-private. Compile its exact safe source region separately.
git show "$base:src/rle.rs" | sed -n '327p;434,489p' >"$dir/expand.rs"
cat >>"$dir/expand.rs" <<'RS'
fn main() {
    let mut dst = [0xcc; 2];
    let mut w = Expand::new(b"A", &[]);
    assert!(!w.fill_next(&mut dst));
    assert_eq!(dst, [65, 0xcc]);
    let mut out = Vec::new();
    assert_eq!(mibz2::rle::unrle_scalar(b"BAAAA", &mut out, 0), Err(mibz2::ErrorKind::RunUnfinished));
    assert_eq!(out, b"B");
    println!("short fill and scalar error prefix: {dst:02x?} {out:02x?}");
}
RS
out=${CARGO_TARGET_DIR:-target}/debug
rustc --edition=2021 --extern mibz2="$out/libmibz2.rlib" "$dir/expand.rs" -o "$dir/expand"
"$dir/expand"
PYTHONPATH="$here" python3 -B - "$out/audit-routes" "$out/audit-probe" <<'PY'
import subprocess, sys
from cases import block, stream, lib, rust
from model import bwt
for n, expected in [(255, "41414141fb"), (256, "41414141fb41"), (259, "41414141fb4141414100")]:
    data = subprocess.check_output(["bzip2", "-1c"], input=b"A"*n)
    r = subprocess.run([sys.argv[1]], input=data, capture_output=True, check=True)
    assert r.stdout[len(r.stdout)//2:].hex() == expected
    assert lib(data) == rust(sys.argv[2], "serial", data) == b"A"*n
    print("bzip2", n, expected)
for k in [6, 7, 252, 255]:
    raw = b"A"*4 + bytes([k])
    o = sorted(raw[i:]+raw[:i] for i in range(5)).index(raw)
    data = stream(block(bwt(raw), o, b"A"*(4+k)))
    assert lib(data) == rust(sys.argv[2], "serial", data) == b"A"*(4+k)
    print("count", k, "shift", k-1, "expanded", 4+k)
PY

cd research/lean-bwt
lake build LeanBwt Mathlib.Algebra.Order.Group.Int Mathlib.Tactic.Set
mkdir -p "$dir/LeanBwt/BackEnd"
cp -as "$PWD/.lake/build/lib/lean/LeanBwt/." "$dir/LeanBwt/"
export LEAN_PATH="$dir:$(lake env printenv LEAN_PATH)"
for f in Error Rle1; do
    m=LeanBwt/BackEnd/$f
    git show "$pin:research/lean-bwt/$m.lean" >"$dir/$m.lean"
    lean -DwarningAsError=true -R "$dir" -o "$dir/$m.olean" "$dir/$m.lean"
done
lean -DwarningAsError=true -R "$here" -o "$dir/BackendCheck.olean" "$here/BackendCheck.lean"
if [[ ${1:-} == --published ]]; then
    "$here/published.sh" "$dir" "$2"
fi
