#!/usr/bin/env python3
"""xb_tables.py (INV1 cross-block): Huffman length-vector repeats in x1 ORDER, split into Open and tiny blocks.

    python3 xb_tables.py

Uses huff_headers.py's parser (bit-aligned magic search + bzip2 1.0.8 header parse) on corpora/wikidata.bz2 and
the block order of research/cost-map/results/block-costs.tsv (is_open, out_bytes). A table "repeats" when its
(alphaSize, code-length vector) equals a table of an EARLIER block of the call (a cache that starts empty at the
call, as any in-call cross-block reuse must), or an earlier table of the same block. Build-free.
"""
import csv
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from huff_headers import bitstring, find_all, parse, BLOCK  # noqa: E402

ROOT = HERE.parents[5]
rows = list(csv.DictReader(open(ROOT / "research/cost-map/results/block-costs.tsv"), delimiter="\t"))
bits = bitstring(ROOT / "corpora/wikidata.bz2")
starts = find_all(bits, BLOCK)
assert len(starts) == len(rows), (len(starts), len(rows))
seen = set()
acc = {"0": [0, 0, 0], "1": [0, 0, 0]}          # tables, repeats, blocks
for r, p in zip(rows, starts):
    h = parse(bits, p)
    a = acc[r["is_open"]]
    a[2] += 1
    for t in range(h["ng"]):
        k = (h["alpha"], h["lens"][t].tobytes())
        a[0] += 1
        a[1] += k in seen
        seen.add(k)
for tag, name in (("1", "Open"), ("0", "tiny")):
    t, rep, nb = acc[tag]
    print(f"{name}: blocks {nb}, tables {t}, length vectors equal to an earlier table of the call {rep} ({rep / t:.4f})")
