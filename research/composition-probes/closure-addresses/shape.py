"""Verify extracted grants against the original audit, choose Q before timing."""

import csv
import hashlib
from pathlib import Path
import struct
import sys

base = Path(sys.argv[1])
with (base / "material/research/synthesis/closing/proof.csv").open() as audit:
    blocks = [r for r in csv.DictReader(audit) if r["rev"] == "0"]
assert len(blocks) == 431
groups = []
identity = hashlib.sha256()
with (base / "pages").open("rb") as f:
    for i, r in enumerate(blocks):
        block, n, start, visits, words, crc = struct.unpack("<6I", f.read(24))
        assert (block, n, visits, words, crc) == tuple(
            int(r[s]) for s in ["block", "n", "live", "words", "crc"]
        )
        assert i == block and n == int(r["period"]) and start < visits <= 131072
        assert 0 < words <= 32768
        f.seek(visits * 8, 1)
        lengths = f.read(words)
        assert min(lengths) > 0 and max(lengths) == int(r["maxlen"])
        text = sum(lengths)
        assert text == int(r["add"]) + int(r["copy"]) and text < (1 << 24)
        f.seek(text, 1)
        raw = f.read(n)
        assert len(raw) == n
        identity.update(raw)
        groups.append((visits, words, text, lengths))
    assert not f.read(1)
print("raw SHA-256", identity.hexdigest())
print("visits, words, text bytes", *(sum(g[i] for g in groups) for i in range(3)))
q = None
print("unit, blocks too large, max units, total bytes")
for size in (1, 2, 4, 8, 16, 32, 64, 128, 256):
    units = [sum(1 + x // size for x in lengths) for _, _, _, lengths in groups]
    print(size, sum(u > 32768 for u in units), max(units), size * sum(units))
    if q is None and max(units) <= 32768:
        q = size
assert q
print("selected", q)
(base / "selected").write_text(str(q) + "\n")
print("program, stored bytes, 64B lines (each array aligned), peak bytes/block")
for name in ("Index", "Unit", "Wide"):
    totals, lines = [], 0
    for m, w, t, lens in groups:
        if name == "Unit":
            arrays = [4*m, q * sum(1 + x // q for x in lens)]
        else:
            arrays = [4*m, 4*w, t] if name == "Index" else [8*m, t]
        totals.append(sum(arrays))
        lines += sum((a + 63) // 64 for a in arrays)
    print(name, sum(totals), lines, max(totals))
