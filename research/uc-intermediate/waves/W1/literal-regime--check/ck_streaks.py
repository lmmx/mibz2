"""Spot-check of the inventor's literal-streak census (s2), computed independently from tour order.
Streak = maximal run of consecutive literal visits (word length 1) in the cyclic tour. Usage: ck_streaks.py ID..."""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402

for i in map(int, sys.argv[1:]):
    b = B.load(i, "x1")
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)
    lit = lens == 1
    # rotate so the tour starts at a non-literal visit (cyclic streaks)
    k0 = int(np.flatnonzero(~lit)[0])
    lit_r = np.roll(lit, -k0)
    lens_r = np.roll(lens, -k0)
    rows_r = np.roll(rows, -k0)
    st, ln, _ = b.runs()
    wown = np.repeat(ln, ln)
    d = np.diff(np.concatenate(([0], lit_r.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    L = e - s
    before = lens_r[s - 1]
    after = lens_r[e % m]
    cls = np.digitize(L, [2, 4, 8, 16, 32, 64])
    hist = np.bincount(cls, weights=L, minlength=7).tolist()
    ge32 = L >= 32
    vis_ge32 = int(L[ge32].sum())
    w1_ge32 = int(sum(int((wown[rows_r[a:z]] == 1).sum()) for a, z in zip(s[ge32], e[ge32])))
    long_after = int(L[after > 16].sum())
    print(json.dumps({"id": i, "m": m, "lit": int(lit.sum()), "streaks": len(L), "hist": hist,
                      "vis_ge32": vis_ge32, "w1_ge32": w1_ge32, "long_after": long_after}), flush=True)
