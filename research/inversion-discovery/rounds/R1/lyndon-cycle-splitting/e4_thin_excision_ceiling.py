"""E4 (ANALYSIS ONLY): ceiling of law-T5 excision applied to THIN co-travel groups -- the only place where
excision could remove Open visits (thick groups' interior rows are already unvisited).

For every maximal L-run R with 2 <= w <= 16 (and, for comparison, w > 16): G_0 = R, G_t = LF^t(G_0) while
G_(t-1) lies inside one L-run; l = chain length (G_l = first interval not inside one run).  Excision of the
group removes rows G_1..G_l from the walk (T5).  Reported (union over groups, no double counting):
  removable_visits  = Open-retained rows in the union of G_1..G_l over thin groups with l >= 2
  chain_steps       = sum l over those groups (interval LF steps the acquisition must perform)
  cuts              = 2 * sum w over those groups (sigma moves G_0 and G_l)
Also the same for full-run tunnels only (G_t equal to a whole run for t < l).
"""
import sys, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B


def chains(b, sel):
    st, ln, by = b.runs()
    n = b.n
    lf = b.lf()
    run_of = np.repeat(np.arange(len(st)), ln)
    idx = np.flatnonzero(sel)
    lo = st[idx].astype(np.int64)
    w = ln[idx].astype(np.int64)
    ell = np.zeros(len(idx), np.int64)
    tunnel = np.ones(len(idx), bool)  # all G_t (t < l) equal to whole runs
    active = np.ones(len(idx), bool)
    marks = []  # (lo, w) of G_t for t>=1
    t = 0
    while active.any():
        a = np.flatnonzero(active)
        r0 = run_of[lo[a]]
        inside = run_of[lo[a] + w[a] - 1] == r0
        whole = inside & (st[r0] == lo[a]) & (ln[r0] == w[a])
        if t > 0:
            tunnel[a[inside & ~whole]] = False
        stop = a[~inside]
        active[stop] = False
        go = a[inside]
        lo[go] = lf[lo[go]]
        ell[go] += 1
        marks.append((go.copy(), lo[go].copy(), w[go].copy()))
        t += 1
        if t > 20000:
            break
    return idx, ell, w, tunnel, marks


def union_rows(n, marks, keep):
    m = np.zeros(n, bool)
    for g, l0, ww in marks:
        k = keep[g]
        if not k.any():
            continue
        l0, ww = l0[k], ww[k]
        # expand intervals [l0, l0+ww)
        tot = int(ww.sum())
        base = np.repeat(l0, ww)
        off = np.arange(tot) - np.repeat(np.cumsum(ww) - ww, ww)
        m[base + off] = True
    return m


def main(ids):
    print("id\tclass\tgroups_l>=2\tsum_w\tmean_l\tp50_l\tp90_l\tchain_steps\tcuts\tremovable_visits\tm\tremovable_pct_m\ttunnel_groups\ttunnel_removable\tsec")
    for i in ids:
        b = B.load(i)
        t0 = time.time()
        st, ln, _ = b.runs()
        ret = b.open_retained()
        m = int(ret.sum())
        for cname, sel in (("thin2-16", (ln >= 2) & (ln <= 16)), ("thick>16", ln > 16)):
            idx, ell, w, tunnel, marks = chains(b, sel)
            keep_full = np.zeros(len(idx), bool)
            keep_full[:] = ell >= 2
            U = union_rows(b.n, marks, keep_full)
            rem = int((U & ret).sum())
            keep_t = keep_full & tunnel
            Ut = union_rows(b.n, marks, keep_t)
            rem_t = int((Ut & ret).sum())
            e = ell[keep_full]
            print(f"{i}\t{cname}\t{int(keep_full.sum())}\t{int(w[keep_full].sum())}\t{e.mean():.2f}\t{int(np.median(e))}\t"
                  f"{int(np.percentile(e,90))}\t{int(e.sum())}\t{2*int(w[keep_full].sum())}\t{rem}\t{m}\t{100*rem/m:.2f}\t"
                  f"{int(keep_t.sum())}\t{rem_t}\t{time.time()-t0:.1f}", flush=True)


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
