"""Check: execution-ordered sources across 12 interleaved lanes (lane = 8 consecutive anchor segments,
i.e. a contiguous tour-time interval). Source y (tour time j') usable by visitor x (time j) for c visits iff
c <= min h(y..x) and the source's lane has executed visits j'..j'+c-1 before x's turn (static round-robin
exec order, copies' acceleration ignored) and j'+c stays inside the source lane interval. ANALYSIS ONLY."""
import sys, json, numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/cylinder-copies")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import cyl2
L = 12
def run(i):
    b = B.load(i); n = b.n; mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    rank_of = np.full(n, -1, np.int64); rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask); trk = rank_of[tr]
    jof = np.empty(m, np.int64); jof[trk] = np.arange(m)
    ell = tl[jof]; psiR = trk[(jof + 1) % m]
    lcp = b.lcp.astype(np.int64); lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1]); twin1 = eqw & (psiR[1:] == psiR[:-1] + 1)
    s = np.zeros(m, bool); v = trk < m - 1; s[v] = twin1[trk[v]]
    ss = np.concatenate((s, s)).astype(np.int8); dd = np.diff(np.concatenate(([0], ss, [0])))
    st, en = np.flatnonzero(dd == 1), np.flatnonzero(dd == -1)
    h2 = np.zeros(2 * m, np.int64); pos = np.flatnonzero(ss)
    h2[pos] = en[np.repeat(np.arange(len(st)), en - st)] - pos
    hp = h2[:m][jof[: m - 1]]
    mark = int(rank_of[b.p]); anchors = np.unique((mark + (np.arange(96) * m) // 96) % m)
    at = np.sort(jof[anchors]); at[0] = 0
    lst = at[::8][:L]; lane_t = np.searchsorted(lst, np.arange(m), side="right") - 1
    lend_l = np.append(lst[1:], m); lane_end = lend_l[lane_t]; loc = np.arange(m) - lst[lane_t]
    lanex = lane_t[jof]; locx = loc[jof]; jx = jof
    best = {"ANY": np.zeros(m, np.int64), "EXEC": np.zeros(m, np.int64), "LANE": np.zeros(m, np.int64)}
    for side in (-1, 1):
        if side < 0: xs = np.arange(1, m); cur = hp[xs - 1].copy()
        else: xs = np.arange(0, m - 1); cur = hp[xs].copy()
        d = 1
        while len(xs):
            keep = cur > 0; xs, cur = xs[keep], cur[keep]
            if not len(xs): break
            y = xs + side * d
            dt = jx[xs] - jx[y]; ok = dt > 0
            np.maximum.at(best["ANY"], xs[ok], np.minimum(cur, dt)[ok])
            same = lanex[xs] == lanex[y]
            okl = ok & same
            capl = np.minimum(dt, lane_end[jx[y]] - jx[y])
            np.maximum.at(best["LANE"], xs[okl], np.minimum(cur, capl)[okl])
            prog = locx[xs] - locx[y] + (lanex[y] < lanex[xs])
            cap = np.where(same, dt, prog); cap = np.minimum(cap, lane_end[jx[y]] - jx[y])
            oke = cap > 0
            np.maximum.at(best["EXEC"], xs[oke], np.minimum(cur, cap)[oke])
            d += 1
            if side < 0:
                valid = xs - d >= 0; xs, cur = xs[valid], cur[valid]; cur = np.minimum(cur, hp[xs - d])
            else:
                valid = xs + d <= m - 1; xs, cur = xs[valid], cur[valid]; cur = np.minimum(cur, hp[xs + d - 1])
    out = dict(id=i, n=n, m=m); endall = np.full(m, m, np.int64)
    for k0 in (1, 4):
        out[f"ANY_k{k0}"] = cyl2.greedy(best["ANY"][trk], tl, 2, k0, endall)
        out[f"LANE_k{k0}"] = cyl2.greedy(best["LANE"][trk], tl, 2, k0, lane_end)
        out[f"EXEC_k{k0}"] = cyl2.greedy(best["EXEC"][trk], tl, 2, k0, lane_end)
    return out
if __name__ == "__main__":
    tot = {}
    for i in map(int, sys.argv[1].split(",")):
        r = run(i)
        for k, v in r.items():
            if isinstance(v, dict):
                t = tot.setdefault(k, [0, 0, 0, 0])
                t[0] += v["copies"]; t[1] += v["copied_visits"]; t[2] += v["copied_bytes"]; t[3] += v["chased"]
            elif k in ("n", "m"): tot[k] = tot.get(k, 0) + v
        print(i, flush=True)
    m, n = tot["m"], tot["n"]
    for k, t in tot.items():
        if isinstance(t, list): print(f"{k:8s} copies {t[0]:9d} visits/m {t[1]/m:.4f} bytes/n {t[2]/n:.4f} chased {t[3]}")
    print("m", m, "n", n)
