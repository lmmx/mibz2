"""Ceilings for literal-visit removal (literal-streaks R1). Literal visits (|W|=1) split by the maximal L-run
width of the visited row; plus the per-width K=2 skip-wiring dead rows and events, for W0 choice.
usage: ceiling.py IDS"""
import sys, json, collections
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
arg = sys.argv[1]
ids = B.ids() if arg == "all" else [int(x) for x in arg.split(",")]
tot = collections.Counter()
litw = np.zeros(17, np.int64); rowsw = np.zeros(17, np.int64)
deadw = np.zeros(17, np.int64); evw = np.zeros(17, np.int64)
for i in ids:
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs(); mask = b.open_retained(); m = int(mask.sum())
    rows, t, lens = b.tour(mask)
    wrow = np.minimum(np.repeat(ln, ln), 17)   # 17 = thick (only p can be thick-retained)
    wv = wrow[rows]
    lit = lens == 1
    litw += np.bincount(wv[lit], minlength=18)[:17] if True else 0
    rowsw += np.bincount(wv, minlength=18)[:17]
    # K=2 skip (y literal, composite <=16), per width of y's run (W0 = 1 to see w=1 as well)
    y = np.roll(rows, -1); ylen = np.roll(lens, -1)
    D = np.full(n, -1, np.int64); R = np.flatnonzero(mask); D[R] = np.arange(m)
    anc = np.zeros(n, bool); anc[R[(D[p] + (np.arange(96) * m) // 96) % m]] = True
    skp = (wrow[y] <= 16) & (y != p) & ~anc[y] & (ylen == 1) & (lens + 1 <= 16)
    sk = skp.tolist(); i_ = 0; jumped = np.zeros(m, bool)
    while i_ < m:
        if i_ + 1 < m and sk[i_]:
            jumped[i_ + 1] = True; i_ += 2
        else:
            i_ += 1
    deadw += np.bincount(wv[jumped], minlength=18)[:17]
    runid = np.repeat(np.arange(len(st)), ln)
    yr = runid[y[skp]]; yw = np.minimum(ln[yr], 17)
    ur, ui = np.unique(yr, return_index=True)
    evw += np.bincount(yw[ui], minlength=18)[:17]
    tot["m"] += m; tot["lit"] += int(lit.sum())
print(json.dumps(dict(tot)))
print("width  rows  literal_visits  K2_dead(W0=1)  K2_run_events")
for w in range(1, 17):
    print(w, int(rowsw[w]), int(litw[w]), int(deadw[w]), int(evw[w]))
print("w>=2 literal:", int(litw[2:17].sum()), " w=1 literal:", int(litw[1]), " p/thick:", int(litw[0]) + int(litw[17 - 1] * 0))
