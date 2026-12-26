#!/usr/bin/env python3
"""Twin pairs by word class in Open's frame (literal = 1 B word, short = 2-16 B, LONG = >= 17 B; Open's tape wlen
is this length - 1).  Short codes are not deduplicated across bands, so a short-word twin is only guaranteed to be a
CODE twin when both ranks sit in one band; the short share bounds what a code-equality twin bitmap may lose.
Usage: python3 twin_class.py ID ...   (x1 train only)"""
import json
import sys

import numpy as np

import twin_check as TC

for a in sys.argv[1:]:
    i = int(a)
    assert i < 117
    b = TC.B.load(i, "x1")
    D = TC.build(b)
    tw, lens = D["twin"], D["lens"]
    idx = np.nonzero(tw)[0]
    wl = lens[idx]
    print(json.dumps({"id": i, "m": int(D["m"]), "twins": int(len(idx)), "lit": int((wl == 1).sum()),
                      "short": int(((wl >= 2) & (wl <= 16)).sum()), "long": int((wl >= 17).sum())}), flush=True)
