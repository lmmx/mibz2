"""Rows touched by the B2 kernel's per-byte descending suffix scan (candidates + non-literal rows passed + the
stopping row), and per-byte scan transitions (literal/non-literal changes = predictable-branch breaks).
Usage: python3 touched.py [x1|distinct] ID [ID ...] -> JSON lines
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W1/literal-regime")
import blocks as B  # noqa: E402
from replay import build, N_ANCH  # noqa: E402

args = sys.argv[1:]
sset = "x1"
if args and args[0] in ("x1", "distinct"):
    sset = args.pop(0)
for a in args:
    i = int(a)
    b = B.load(i, sset)
    m, nxt, wl, tt, Fb, root = build(b)
    lit = wl == 1
    at = [(root + j * m // N_ANCH) % m for j in range(N_ANCH)]
    lit[at] = False
    lit[root] = False
    rs = np.searchsorted(Fb, np.arange(257))
    touched = cand = trans = buckets = 0
    for c in range(255, -1, -1):
        lo, hi = int(rs[c]), int(rs[c + 1])
        if hi <= lo:
            continue
        buckets += 1
        prev = None
        for x in range(hi - 1, lo - 1, -1):
            touched += 1
            cur = bool(lit[x])
            if prev is not None and cur != prev:
                trans += 1
            prev = cur
            if not cur:
                continue
            if nxt[x] < hi:
                break
            cand += 1
    print(json.dumps(dict(id=i, m=m, touched=touched, cand=cand, transitions=trans, buckets=buckets)), flush=True)
