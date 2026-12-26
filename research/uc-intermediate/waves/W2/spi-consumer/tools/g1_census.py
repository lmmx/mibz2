"""Guard census for SPI word-level RLE1 (E0, exact): per block, does the one-byte word ',' exist (two adjacent commas,
or T[0] == ','), and does a run of >= 4 commas exist (the only quartet that can cross a word boundary)?
usage: python3 tools/g1_census.py SSET train|dev"""
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402

sset, which = sys.argv[1], sys.argv[2]
tr, he = B.split(sset)
assert which in ("train", "dev")          # never HELD
ids = tr
g1 = g4 = 0
bad = []
for i in ids:
    T = B.load(i, sset).T
    c = T == ord(",")
    two = bool((c[1:] & c[:-1]).any()) or bool(c[0])
    four = bool((c[3:] & c[2:-1] & c[1:-2] & c[:-3]).any())
    g1 += two
    g4 += four
    if two:
        bad.append(i)
print(f"{sset} {which}: blocks {len(ids)}  word ',' present (G1 refusal) {g1}  comma quartet present (G1* refusal) {g4}  G1 blocks {bad[:20]}")
