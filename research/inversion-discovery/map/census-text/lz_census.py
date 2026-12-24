#!/usr/bin/env python3
"""12-block text-side census (ANALYSIS ORACLES sa, lcp, T, isa): LZ77 (exact linear, self-referential,
nearest-in-rank earlier source), lex-parse (cyclic, copy PLCP bytes from the predecessor row's rotation),
Phi parse (cut at sa[run heads]), phrase-end row classes vs base rates, source rank and text distances,
retained-visit catch-up distances, RLE1 pattern splits, periodic stretches (smallest period q <= 64, length
>= 2q) and long-repeat coverage. usage: python3 lz_census.py [ids...]  -> results/lz_census.json
"""
import json
import pathlib
import sys
import time

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
sys.path.insert(0, str(HERE))
import blocks as B  # noqa: E402
import ct  # noqa: E402

FIT = [47, 120, 194, 85, 5, 41]  # B.split() fit, m/n quantiles 0, .2, .4, .6, .8, 1
HELD = [359, 367, 305, 321, 399, 387]  # held-out, same quantiles
LAM = [2, 8, 16, 32, 64, 128, 256, 1024]


def bucket(v, edges):
    """counts of v in [e0,e1), [e1,e2) ... last open-ended; edges ascending"""
    idx = np.searchsorted(edges, v, side="right") - 1
    return np.bincount(idx, minlength=len(edges))[: len(edges)]


def row_classes(b):
    n = b.n
    st, ln, _ = b.runs()
    head = np.zeros(n, bool)
    head[st] = True
    tail = np.zeros(n, bool)
    tail[st + ln - 1] = True
    w = np.repeat(ln, ln)
    thin = w <= 16
    prim = np.zeros(n, bool)
    prim[b.p] = True
    bound = head | tail
    return dict(
        retained=b.open_retained(),
        run_head=head,
        run_tail=tail,
        run_bound=bound,
        thin=thin,
        thin_head=head & thin,
        thin_bound=bound & thin,
        thick_head=head & ~thin,
        thick_bound=bound & ~thin,
        thick_interior=~thin & ~bound,
        width1=w == 1,
        primary=prim,
    )


def classify(rows, cls):
    return {k: float(v[rows].mean()) for k, v in cls.items()}


def parse_stats(st, ln, n):
    d = dict(count=int(len(st)), mean=float(n / len(st)))
    for q in (50, 90, 99):
        d[f"p{q}"] = float(np.percentile(ln, q))
    d["max"] = int(ln.max())
    d["lw_mean"] = float((ln.astype(np.float64) ** 2).sum() / n)
    for lam in LAM:
        d[f"bytes_ge{lam}"] = float(ln[ln >= lam].sum() / n)
        d[f"count_ge{lam}"] = float((ln >= lam).mean())
    return d


def rle1_splits(bounds, P):
    """number of cuts b (between b-1 and b) with a pattern s < b <= s+4"""
    if len(P) == 0:
        return 0
    j = np.searchsorted(P, bounds, side="left") - 1  # largest s < b
    ok = j >= 0
    s = np.where(ok, P[np.maximum(j, 0)], -10)
    return int((ok & (bounds <= s + 4)).sum())


def catchup(bounds, R, n):
    """forward distance from b to the next retained time >= b; backward to the last retained time <= b"""
    i = np.searchsorted(R, bounds, side="left")
    fwd = np.where(i < len(R), R[np.minimum(i, len(R) - 1)] - bounds, R[0] + n - bounds)
    j = np.searchsorted(R, bounds, side="right") - 1
    bwd = np.where(j >= 0, bounds - R[np.maximum(j, 0)], bounds + n - R[-1])
    e = [0, 1, 4, 8, 16, 64, 10**9]
    return dict(
        fwd_mean=float(fwd.mean()),
        bwd_mean=float(bwd.mean()),
        fwd_hist=(bucket(fwd, e) / len(bounds)).round(4).tolist(),
        bwd_hist=(bucket(bwd, e) / len(bounds)).round(4).tolist(),
        edges=e[:-1],
    )


def coverage_from(lens_at, n, lam):
    pos = np.arange(n, dtype=np.int64)
    arr = np.where(lens_at >= lam, pos + lens_at, -1)
    reach = np.maximum.accumulate(arr)
    return float((reach > pos).mean())


def periodic(T):
    runs, cls = ct.periodic_runs(T, 64)
    n = len(T)
    qe = [1, 2, 3, 5, 9, 17, 33, 65]
    qn = ["q1", "q2", "q3_4", "q5_8", "q9_16", "q17_32", "q33_64"]
    out = {}
    # union coverage by smallest covering q class (all runs: length >= 2q)
    qi = np.searchsorted(qe, cls[cls > 0], side="right") - 1
    cov = np.bincount(qi, minlength=len(qn))[: len(qn)] / n
    out["cov_all"] = dict(zip(qn, cov.round(5).tolist()))
    out["cov_all_total"] = float((cls > 0).mean())
    nr = {nm: 0 for nm in qn}
    rl = {nm: 0 for nm in qn}
    for q, (a, e) in runs.items():
        nm = qn[np.searchsorted(qe, q, side="right") - 1]
        nr[nm] += int(len(a))
        rl[nm] += int((e - a).sum())
    out["runs"] = nr
    out["run_len_sum"] = rl
    # coverage by runs of length >= lam (any q <= 64), and by q >= 2 only
    for lam in (8, 16, 32, 64, 256):
        diff = np.zeros(n + 1, np.int64)
        diff2 = np.zeros(n + 1, np.int64)
        for q, (a, e) in runs.items():
            k = (e - a) >= lam
            np.add.at(diff, a[k], 1)
            np.add.at(diff, e[k], -1)
            if q >= 2:
                np.add.at(diff2, a[k], 1)
                np.add.at(diff2, e[k], -1)
        out[f"cov_len_ge{lam}"] = float((np.cumsum(diff[:-1]) > 0).mean())
        out[f"cov_len_ge{lam}_q2p"] = float((np.cumsum(diff2[:-1]) > 0).mean())
    return out


def one(i):
    t0 = time.time()
    b = B.load(i)
    n = b.n
    isa = b.isa()
    sa = b.sa.astype(np.int64)
    st_r, ln_r, _ = b.runs()
    cls = row_classes(b)
    res = dict(id=i, n=n, r=int(len(st_r)), m=int(cls["retained"].sum()))
    res["base"] = {k: float(v.mean()) for k, v in cls.items()}
    R = np.sort(sa[np.flatnonzero(cls["retained"])])
    P, _ = ct.rle1_patterns(b.T)
    res["rle1_patterns"] = int(len(P))

    # ---- LZ77
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    lz = parse_stats(st, ln, n)
    cp = LPF[st] > 0
    lz["literals"] = int((~cp).sum())
    lz["len1_copies"] = int(((LPF[st] == 1)).sum())
    e = [1, 2, 3, 5, 17, 257, 4097, 10**9]
    dc = DIST[st[cp]]
    lz["rankdist_edges"] = e[:-1]
    lz["rankdist_count"] = (bucket(dc, e) / cp.sum()).round(4).tolist()
    lz["rankdist_bytes"] = (np.bincount(np.searchsorted(e, dc, side="right") - 1, weights=ln[cp],
                                        minlength=len(e))[: len(e)] / ln[cp].sum()).round(4).tolist()
    td = st[cp] - SRC[st[cp]]
    et = [1, 17, 65, 1025, 16385, 131073, 10**9]
    lz["textdist_edges"] = et[:-1]
    lz["textdist_count"] = (bucket(td, et) / cp.sum()).round(4).tolist()
    lz["textdist_bytes"] = (np.bincount(np.searchsorted(et, td, side="right") - 1, weights=ln[cp],
                                        minlength=len(et))[: len(et)] / ln[cp].sum()).round(4).tolist()
    lz["self_overlap"] = float((SRC[st[cp]] + ln[cp] > st[cp]).mean())
    # end rows: last copied byte rows (rotations share exactly 1 byte) and the following rows
    full = cp & (st + ln < n)
    tl = st[full] + ln[full] - 1
    sl = SRC[st[full]] + ln[full] - 1
    lz["endrow_rankdist_count"] = (bucket(np.abs(isa[tl] - isa[sl]), e) / full.sum()).round(4).tolist()
    lz["nextrow_rankdist_count"] = (bucket(np.abs(isa[tl + 1] - isa[sl + 1]), e) / full.sum()).round(4).tolist()
    bnd = st[1:]  # cut positions (phrase starts after the first; the next phrase's row is isa[bnd])
    lz["end_next_row"] = classify(isa[bnd], cls)
    lz["end_last_row"] = classify(isa[bnd - 1], cls)
    lz["catchup"] = catchup(bnd, R, n)
    vis = np.diff(np.searchsorted(R, np.append(st, n)))
    lz["visits_per_phrase_mean"] = float(vis.mean())
    lz["phrases_without_visit"] = float((vis == 0).mean())
    lz["bytes_in_phrases_without_visit"] = float(ln[vis == 0].sum() / n)
    lz["rle1_splits"] = rle1_splits(bnd, P)
    res["lz77"] = lz

    # ---- lex-parse
    lst, lln = ct.lex_parse(b.sa, b.lcp, isa)
    lx = parse_stats(lst, lln, n)
    lb = lst[1:]
    lx["end_next_row"] = classify(isa[lb], cls)
    lx["end_last_row"] = classify(isa[lb - 1], cls)
    lx["rle1_splits"] = rle1_splits(lb, P)
    lx["v_over_r"] = float(len(lst) / len(st_r))
    lx["v_over_z"] = float(len(lst) / len(st))
    # lex boundaries that are also LZ77 boundaries
    lx["shared_with_lz77"] = float(np.isin(lb, bnd).mean())
    res["lex"] = lx

    # ---- Phi parse (cut at sa[run heads])
    Pphi = np.sort(sa[st_r])
    pl = np.diff(np.append(Pphi, Pphi[0] + n))
    ph = parse_stats(Pphi, pl, n)
    pb = Pphi[Pphi > 0]
    ph["rle1_splits"] = rle1_splits(pb, P)
    ph["lz77_bounds_that_are_phi"] = float(np.isin(bnd, Pphi).mean())
    ph["lex_bounds_that_are_phi"] = float(np.isin(lb, Pphi).mean())
    res["phi"] = ph

    # ---- long repeats coverage
    k = isa
    up = b.lcp[k].astype(np.int64)
    dn = np.where(k + 1 < n, b.lcp[np.minimum(k + 1, n - 1)], 0).astype(np.int64)
    MR = np.minimum(np.maximum(up, dn), n - np.arange(n))
    res["cov_repeat_anywhere"] = {lam: coverage_from(MR, n, lam) for lam in LAM}
    res["cov_repeat_previous"] = {lam: coverage_from(LPF, n, lam) for lam in LAM}
    res["cov_lz77_phrases"] = {lam: lz[f"bytes_ge{lam}"] for lam in LAM}

    # ---- periodic
    res["periodic"] = periodic(b.T)
    res["secs"] = round(time.time() - t0, 1)
    return res


def main():
    ids = [int(x) for x in sys.argv[1:]] or FIT + HELD
    res = HERE / "results"
    res.mkdir(exist_ok=True)
    path = res / ("lz_census.json" if not sys.argv[1:] else "lz_census_subset.json")
    allr = []
    for i in ids:
        r = one(i)
        allr.append(r)
        print(i, "z", r["lz77"]["count"], "mean %.2f" % r["lz77"]["mean"], "v", r["lex"]["count"],
              "secs", r["secs"], flush=True)
        path.write_text(json.dumps(allr, indent=1))


if __name__ == "__main__":
    main()
