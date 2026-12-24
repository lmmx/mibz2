"""Share of variant-B phrases with a non-empty copy (each needs a source time). usage: python3 zb_copies.py IDS"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import common as C  # noqa: E402
import lz  # noqa: E402

for i in map(int, sys.argv[1:]):
    b = C.B.load(i)
    out, _ = lz.parse(b)
    st, ln, src = out["B"]
    print(json.dumps(dict(id=i, zB=len(st), copies=int((ln >= 2).sum()), mean_len=round(float(ln.mean()), 2))), flush=True)
