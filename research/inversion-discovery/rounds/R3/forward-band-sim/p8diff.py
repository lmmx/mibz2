"""Why P8's band_sim.py screen undercounts Open's bands by 0-7 per block (analysis only; oracle sa/isa).

band_sim.py merges row-adjacent R rows a, a+1 when: equal return length w, no L-run head among the a+1
path rows at times t+1..t+w-1, and F[a] == F[a+1].  That proves parallel paths y_j(a+1) = y_j(a) + 1 for
j <= w-1 and equal bytes F[y_j] for j <= w-2, but NOT F[y_{w-1}(a)] == F[y_{w-1}(a+1)]: the two last rows
are adjacent F-rows that may straddle an F-bucket boundary (different last byte, Open's seal cuts there).
This script lists every pair band_sim merges but the exact simulation (fsim.py) breaks, and classifies it.
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import blocks as B  # noqa: E402
import fsim  # noqa: E402


def run(i):
    b = B.load(i); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa(); L = b.L
    st, ln, ch = b.runs()
    R = b.open_retained(16)
    rowsR = np.flatnonzero(R); m = len(rowsR)
    tR = sa[rowsR]; pos = np.sort(tR)
    k = np.searchsorted(pos, tR, side='right')
    nxt = np.where(k < m, pos[np.minimum(k, m - 1)], pos[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    F = np.sort(L, kind='stable')
    a, a2 = rowsR[:-1], rowsR[1:]
    t2 = tR[1:]
    hc = CH[t2 + w[1:]] - CH[t2 + 1]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & (hc == 0) & (F[a] == F[a2])
    # exact breaks from fsim: D-starts of bands
    T = fsim.piece_table(b); S = fsim.simulate(b, T)
    Dstarts = np.array(sorted(bd[0] for bd in S["bands"]))
    exact_same = np.ones(m - 1, bool); exact_same[Dstarts[1:] - 1] = False  # pair (D, D+1) breaks if D+1 is a start
    diff = np.flatnonzero(same & ~exact_same)
    other = np.flatnonzero(~same & exact_same)
    out = dict(block=i, screen_bands=int(1 + (~same).sum()), exact_bands=len(S["bands"]),
               screen_merges_exact_breaks=len(diff), exact_merges_screen_breaks=len(other))
    cls = []
    for d in diff.tolist():
        ww = int(w[d])
        ya = isa[(tR[d] + ww - 1) % n]; yb = isa[(tR[d + 1] + ww - 1) % n]
        cls.append(dict(D=d, w=ww, last_rows=(int(ya), int(yb)), last_bytes=(int(F[ya]), int(F[yb])),
                        bucket_straddle=bool(F[ya] != F[yb]), adjacent=bool(yb == ya + 1)))
    out["cases"] = cls
    out["all_bucket_straddles"] = all(c["bucket_straddle"] and c["adjacent"] for c in cls)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
