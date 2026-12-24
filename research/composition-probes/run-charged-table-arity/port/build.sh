#!/usr/bin/env bash
# Production's scanner at PIN and the same files with production.patch, side by side in one binary.
set -euo pipefail
cd "$(dirname "$0")"
PIN=1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b
root=$(git rev-parse --show-toplevel)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
git -C "$root" archive "$PIN" src/bits.rs src/huff.rs src/block.rs | tar -x -C "$work"
mkdir -p src/base src/new
cp "$work"/src/*.rs src/base/
(cd "$work" && git apply "$root/research/composition-probes/run-charged-table-arity/port/production.patch")
cp "$work"/src/*.rs src/new/
python3 - <<'PY'
for d in ("base", "new"):
    p = f"src/{d}/block.rs"
    s = open(p).read()
    s = s[: s.index("#[cfg(test)]\nmod tests")]
    s += "\nimpl ScanScratch{pub fn kinds(&self,g:usize)->&Huff{&self.tables[g]} pub fn runs(&self)->&[(u8,u16)]{&self.runs[..]}}\n"
    open(p, "w").write(s)
p = "src/new/huff.rs"
s = open(p).read()
open(p, "w").write(s.replace("#[cfg(test)]\n    pub(crate) fn kind", "pub(crate) fn kind"))
PY
cargo build --release
