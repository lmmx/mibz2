"""Add the probe to an overlay copy of the crate. Shipped functions keep their bodies; the one
change inside a shipped loop is `if S::STORE` around symbol stores, constant true for SymBuf."""
import re, sys
from pathlib import Path

out, here = Path(sys.argv[1]), Path(sys.argv[2])
huff = out / "src/huff.rs"
t = huff.read_text()


def sub(t, old, new, n=1):
    assert t.count(old) == n, (old, t.count(old))
    return t.replace(old, new)


t = sub(t, "pub(crate) trait SymSink {", "pub(crate) trait SymSink {\n    const STORE: bool = true;")
t = sub(t, "$batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());",
        "if S::STORE { $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes()); }")
t = sub(t, "$batch[idx] = (e >> SYM1) as u8;", "if S::STORE { $batch[idx] = (e >> SYM1) as u8; }")
t = sub(t, "chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());",
        "if S::STORE { chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes()); }")
t = sub(t, "chunk[ck & CHUNK_MASK] = s;", "if S::STORE { chunk[ck & CHUNK_MASK] = s; }")
huff.write_text(t)

block = out / "src/block.rs"
block.write_text(block.read_text() + (here / "probe_block.rs").read_text())

runs = out / "src/runs.rs"
r = runs.read_text()
start = r.index("unsafe fn front_avx2_u8(")
end = r.index("\n}\n", start) + 3
body = r[start:end]
body = sub(body, "unsafe fn front_avx2_u8(", "pub(super) unsafe fn front_bitmaps_supplied(")
# Pass 1 deleted: lit and one arrive filled
a = body.index("    let words = m / 64 + 3;")
b = body.index("    let end = m;")
body = body[:a] + body[b:]
gen = "use super::super::*;\n#[target_feature(enable = \"avx2,bmi1,bmi2,lzcnt,popcnt\")]\n" + body
(out / "src/runs/handoff").mkdir()
(out / "src/runs/handoff/supplied.rs").write_text(gen)
(out / "src/runs/handoff.rs").write_text((here / "probe_runs.rs").read_text())
runs.write_text(r + "\n#[doc(hidden)]\npub mod handoff;\n")
(out / "examples/handoff.rs").write_text("fn main() { mibz2::runs::handoff::main() }\n")
