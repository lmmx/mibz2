"""Depth of the pass-through run forest (chain compression by pointer jumping needs ceil(log2(depth)) rounds of
r gathers).  A run k is pass-through when its rows lie inside one F-piece s(k), s(k) is not a separator run and
not p's run; chains follow k -> s(k).  Depth = steps to the first non-pass-through run.
usage: python3 forest_depth.py SSET SEP ID [ID ...]     (TRAIN / DEV only)
"""
import json, sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402
from census import lf_starts  # noqa: E402

sset, sep = sys.argv[1], ord(sys.argv[2])
for i in map(int, sys.argv[3:]):
    assert (i < 117) if sset == "x1" else (i % 50 == 0)
    b = B.load(i, sset)
    st, ln, by = b.runs(); st = st.astype(np.int64); ln = ln.astype(np.int64); by = by.astype(np.int64)
    lfst = lf_starts(b.L, st, ln, by)
    oq = np.argsort(lfst, kind="stable"); q_st = lfst[oq]
    J0 = np.searchsorted(q_st, st, side="right") - 1
    J1 = np.searchsorted(q_st, st + ln - 1, side="right") - 1
    kp = int(np.searchsorted(st, b.p, side="right") - 1)
    s = oq[J0]
    pt = (J0 == J1) & (by[s] != sep) & (s != kp)
    nxt = np.where(pt, s, np.arange(len(st)))
    # exact depth by iterating (vectorised doubling)
    # pointer doubling: d(k) = steps to the root, c(k) = current pointer; live(t) = elements still moving
    d = pt.astype(np.int64); c = nxt.copy(); rounds = 0; live_sum = 0
    while True:
        mv = pt[c]                  # c is still a pass-through run: keep jumping
        if not mv.any():
            break
        live_sum += int(mv.sum())
        d = d + np.where(mv, d[c], 0)
        c = np.where(mv, c[c], c)
        rounds += 1
        if rounds > 40:             # a cycle (only possible when a psi-cycle holds no X row): refuse
            break
    print(json.dumps(dict(id=i, r=len(st), pass_through=int(pt.sum()), max_depth=int(d.max()),
                          mean_depth_pt=round(float(d[pt].mean()), 3), p99=int(np.percentile(d[pt], 99)),
                          doubling_rounds=rounds, live_element_rounds_per_r=round(live_sum / len(st), 3),
                          cycles=bool(np.any(pt[c])))))
