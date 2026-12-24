"""R1 visit-lower-bound: counts on captured blocks (analysis oracles only; nothing here is a decoder).

usage: python3 analysis.py ID [ID ...]   -> one JSON line per block on stdout
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import lz  # noqa: E402
import tourstats as TS  # noqa: E402

COSTS = {}
for i, line in enumerate(open("/home/user/mibz2/research/cost-map/results/block-costs.tsv")):
    f = line.rstrip("\n").split("\t")
    if i == 0:
        head = f
        continue
    COSTS[int(f[0])] = dict(zip(head, f))


def context_classes(by, ln, a):
    """exact class id per run: (byte, width) of runs i-a .. i+a, sentinel -1 past the block ends"""
    r = len(by)
    cols = []
    for d in range(-a, a + 1):
        idx = np.arange(r) + d
        ok = (idx >= 0) & (idx < r)
        cb = np.full(r, -1, np.int64)
        cw = np.full(r, -1, np.int64)
        cb[ok] = by[idx[ok]]
        cw[ok] = ln[idx[ok]]
        cols += [cb, cw]
    K = np.stack(cols, axis=1)
    _, cls = np.unique(K, axis=0, return_inverse=True)
    return cls.ravel()


def containment(b, S_rows, radii=(0, 1, 2, 3), off_radii=(0, 1)):
    st, ln, by = b.runs()
    r = len(st)
    run_of = np.repeat(np.arange(r), ln)
    off = np.arange(b.n) - st[run_of]
    need_runs = np.unique(run_of[S_rows])
    res = dict(X_run=int(ln[need_runs].sum()), runs_hit=len(need_runs))
    for a in radii:
        cls = context_classes(by.astype(np.int64), ln.astype(np.int64), a)
        need = np.zeros(cls.max() + 1, bool)
        need[cls[need_runs]] = True
        res[f"X_a{a}"] = int(ln[need[cls]].sum())
        res[f"classes_a{a}"] = int(cls.max() + 1)
        if a in off_radii:
            key = cls[run_of].astype(np.int64) * (b.n + 1) + off
            nk = np.unique(key[S_rows])
            res[f"Xoff_a{a}"] = int(np.isin(key, nk).sum())
    thin = np.repeat(ln <= 16, ln)
    res["S_in_thin"] = int(thin[S_rows].sum())
    return res


def gaps(b, S_times, mask):
    """psi-steps from the last retained time <= t to t, summed over targets t (stepping model)"""
    Rt = np.sort(b.sa[np.flatnonzero(mask)].astype(np.int64))
    j = np.searchsorted(Rt, S_times, side="right") - 1
    g = S_times - Rt[j]
    return int(mask.sum()), int(g.sum()), int(g.max()), float(np.mean(g))


def main(ids):
    for i in ids:
        t0 = time.time()
        b = B.load(i)
        n, p = b.n, b.p
        st, ln, by = b.runs()
        out, _ = lz.parse(b)
        bad = lz.check(b, out, samples=500)
        isa = b.isa()
        rec = dict(id=i, n=n, r=len(st), m=int(COSTS[i]["m"]), bands=int(COSTS[i]["bands"]),
                   steps=int(COSTS[i]["steps"]), long_spells=int(COSTS[i]["long_spells"]), lz_bad=bad)
        for v in "AB":
            s, l, src = out[v]
            rec[f"z{v}"] = len(s)
        # targets: A = phrase starts (rank needed to find the next source / resume); B = literal rows
        sA = out["A"][0]
        sB = out["B"][0] + out["B"][1] - 1  # literal position = last position of the B phrase
        SA_rows = isa[sA]
        SB_rows = isa[sB]
        rec["contA"] = containment(b, SA_rows)
        rec["contB"] = containment(b, SB_rows, radii=(0, 2), off_radii=())
        # stepping model with width-threshold retained sets
        g = {}
        for L in (16, 32, 64, 128, 255, 10 ** 9):
            mask = np.repeat(ln <= L, ln)
            mask[p] = True
            g[str(L)] = gaps(b, sA, mask)
        mask = np.zeros(n, bool)
        mask[st] = True
        mask[p] = True
        g["starts"] = gaps(b, sA, mask)
        rec["gapsA"] = g
        # tour statistics for several retained sets
        H = TS.Hasher(b.T)
        fams = {}
        for Lw in (8, 16, 32, 64):
            mask = b.open_retained(Lw)
            fams[f"open{Lw}"] = TS.stats(b, mask, H)
        mask = b.open_retained()
        mask[st[ln > 16]] = True
        fams["open16+strip_heads"] = TS.stats(b, mask, H)
        mask = np.zeros(n, bool)
        mask[st] = True
        mask[p] = True
        fams["runstarts"] = TS.stats(b, mask, H)
        mask = np.zeros(n, bool)
        mask[st + ln - 1] = True
        mask[p] = True
        fams["runends"] = TS.stats(b, mask, H)
        mask = np.zeros(n, bool)
        mask[SA_rows] = True
        mask[p] = True
        fams["lzA_starts"] = TS.stats(b, mask, H)
        # F-bucket of the most frequent byte (a single row interval: k(R) = 1 (+ p))
        F = np.sort(b.L)
        c = int(np.bincount(b.L, minlength=256).argmax())
        mask = F == c
        mask[p] = True
        fams[f"fbucket_{c}"] = TS.stats(b, mask, H)
        rec["tour"] = fams
        rec["secs"] = round(time.time() - t0, 1)
        print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]])
