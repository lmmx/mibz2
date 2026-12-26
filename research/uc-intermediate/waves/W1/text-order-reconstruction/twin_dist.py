#!/usr/bin/env python3
"""Source distance (target text position - source text position, bytes) of the BEST_STRICT twin co-travel copies,
theta 4 and 8, and the copied bytes per copy; the emit memcpy reads the source bytes back from the fresh output.
Usage: python3 twin_dist.py ID ...  (x1 train only).  Reuses twin_check.build / chain rule."""
import json
import sys

import numpy as np

import twin_check as TC

EDGES = [0, 4096, 32768, 262144, 10**9]
for a in sys.argv[1:]:
    i = int(a)
    assert i < 117
    b = TC.B.load(i, "x1")
    D = TC.build(b)
    m, vis_rank, nxt, pos = D["m"], D["vis_rank"].tolist(), D["nxt"].tolist(), D["pos"].tolist()
    tw_cum = np.concatenate(([0], np.cumsum(D["twin"]))).tolist()
    vpos = D["vpos"].tolist() + [b.n]
    out = {"id": i}
    for th in (4, 8):
        walked = [False] * m
        hist = [0] * 4
        nb = 0
        i0 = 0
        while i0 < m:
            r = vis_rank[i0]
            best_h, best_rp = 0, -1
            for dl in range(1, 16):
                for rp in (r - dl, r + dl):
                    if 0 <= rp < m and walked[rp] and TC.chain_ok(tw_cum, rp, r):
                        s, h = rp, 0
                        while i0 + h < m and TC.chain_ok(tw_cum, s, s + (r - rp)) and walked[s]:
                            h += 1
                            s = nxt[s]
                        if h > best_h:
                            best_h, best_rp = h, rp
            if best_h >= th:
                dist = pos[r] - pos[best_rp]
                assert dist > 0
                for k in range(4):
                    if EDGES[k] <= dist < EDGES[k + 1]:
                        hist[k] += 1
                nb += vpos[i0 + best_h] - vpos[i0]
                i0 += best_h
            else:
                walked[r] = True
                i0 += 1
        out[f"t{th}"] = {"dist_hist": hist, "bytes": nb}
    print(json.dumps(out), flush=True)
