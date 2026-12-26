"""Reconciler's corrected copy of the checkpoint's test_prose_fixture (test_reductions.py). The checkpoint maps X rows to
text positions with inv_sa (the inverse of the rotation order) where it needs sa itself, so its p_psi_X, D and Lambda
columns are wrong (Lambda must equal n when D = V, e.g. the absent separator). Here t_X = sa[xr].
usage (from the repo root): python3 -I prose_fixed.py"""
import pathlib
import numpy as np
raw = pathlib.Path("tests/fixtures/induction-prose.txt").read_bytes(); n = len(raw)
arr = raw + raw
sa = sorted(range(n), key=lambda i: arr[i: i + n])
L = np.array([raw[(i - 1) % n] for i in sa], dtype=np.uint8); p = sa.index(0)
sa_a = np.array(sa, dtype=np.int64)
for name, ch in [("space", 32), ("comma", 44), ("dot", 46), ("z_rare", ord("z")), ("nul_absent", 0)]:
    X = (L == ch); X[p] = True
    xr = np.flatnonzero(X); V = len(xr)
    t_X = sa_a[xr]                                   # FIX: text position of each X row
    o = np.argsort(t_X, kind="stable"); tour_t = t_X[o]
    wl = np.diff(np.append(tour_t, n))
    rank_X = np.full(n, -1, np.int64); rank_X[xr] = np.arange(V)
    tr = rank_X[xr[o]]; psi_X = np.empty(V, np.int64); psi_X[tr] = np.roll(tr, -1)
    pp = 1 + int(np.count_nonzero(psi_X[1:] != psi_X[:-1] + 1)) if V else 0
    words = set(raw[int(s): int(s) + int(w)] for s, w in zip(tour_t, wl))
    print(f"{name:10s} n={n} V={V} p_psi_X={pp} D={len(words)} Lambda={sum(map(len, words))} (sum of all word lengths = {int(wl.sum())})")
