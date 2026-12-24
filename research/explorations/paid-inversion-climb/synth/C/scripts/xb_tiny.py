#!/usr/bin/env python3
"""xb_tiny.py (INV1 cross-block): do the x1 tiny blocks (n < 65,536; 198 of 431) repeat in content, in x1 order?

    python3 xb_tiny.py      # repository root or anywhere; reads corpora/wikidata.bz2 and block-costs.tsv

Decompresses the pinned x1 corpus with Python's bz2 module, slices the output by the per-block out_bytes of
research/cost-map/results/block-costs.tsv (block order = stream order; the sum is checked against the
decompressed length), and counts exact content repeats of tiny blocks against every EARLIER block (a cache that
starts empty at the call, as any in-call cross-block reuse must). Build-free.
"""
import bz2
import csv
import hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[6]
rows = list(csv.DictReader(open(ROOT / "research/cost-map/results/block-costs.tsv"), delimiter="\t"))
data = bz2.decompress((ROOT / "corpora/wikidata.bz2").read_bytes())
sizes = [int(r["out_bytes"]) for r in rows]
assert sum(sizes) == len(data), (sum(sizes), len(data))
seen = {}
tiny = rep = rep_bytes = 0
tiny_bytes = 0
open_rep = 0
o = 0
for r, s in zip(rows, sizes):
    h = hashlib.sha256(data[o:o + s]).digest()
    o += s
    if r["is_open"] == "0":
        tiny += 1
        tiny_bytes += s
        if h in seen:
            rep += 1
            rep_bytes += s
    elif h in seen:
        open_rep += 1
    seen[h] = seen.get(h, 0) + 1
print(f"blocks {len(rows)}; tiny {tiny} ({tiny_bytes} B); tiny blocks whose content equals an earlier block: "
      f"{rep} ({rep_bytes} B); Open blocks equal to an earlier block: {open_rep}; decompressed {len(data):,} B")
