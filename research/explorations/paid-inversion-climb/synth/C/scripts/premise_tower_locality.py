"""Build-free census: exact thin towers on the 16 captures, and the rank-space locality of each
absorbed level relative to its predecessor level (synthesiser check of the currency-law premise).
Reproduces map/theory-structure.md Appendix A removed counts first (W1nocap 630,085; W2nocap 235,311 on x1).
"""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/captures")
from load import blocks, load

WIN = [64 // 4, 4096 // 4, 32768 // 4, 262144 // 4]   # retained-rank windows: line, page, L1d, L2 (4 B a row)
agg = {}
for b in blocks():
    tag = b[0]
    B = load(b)
    n, p = B.n, B.p
    L = np.asarray(B.L); psi = np.asarray(B.psi).astype(np.int64); thin = np.asarray(B.thin)
    lf = np.empty(n, np.int64); lf[psi] = np.arange(n)
    br = np.zeros(n, bool); br[0] = True
    br[1:] |= L[1:] != L[:-1]
    br[1:] |= thin[1:] != thin[:-1]
    br[p] = True
    if p + 1 < n:
        br[p + 1] = True
    starts = np.flatnonzero(br); ends = np.append(starts[1:], n); w = ends - starts
    rid = np.cumsum(br) - 1
    R = len(starts)
    tr = thin[starts] & (starts != p)
    v = lf[starts]; pj = rid[v]
    exact = tr & thin[v] & (starts[pj] == v) & (w[pj] == w) & (pj != np.arange(R))
    succ = np.full(R, -1, np.int64)
    succ[pj[exact]] = np.flatnonzero(exact)
    # retained rank of each row (thin rows only, rank order)
    rr = np.cumsum(thin) - 1
    heads = np.flatnonzero((succ >= 0) & ~exact)
    m = int(thin.sum())
    for W0 in (1, 2):
        hs = heads[w[heads] >= W0]
        removed = 0; levels = 0
        dist = []; wts = []; wid = []
        for h in hs:
            cur = h; nxt = succ[cur]
            while nxt >= 0:
                levels += 1; removed += int(w[h])
                dist.append(abs(int(rr[starts[nxt]]) - int(rr[starts[cur]])))
                wts.append(int(w[h])); wid.append(int(w[h]))
                cur = nxt; nxt = succ[cur]
        d = np.array(dist); wt = np.array(wts)
        a = agg.setdefault((tag, W0), dict(m=0, removed=0, levels=0, d=[], wt=[]))
        a["m"] += m; a["removed"] += removed; a["levels"] += levels; a["d"].append(d); a["wt"].append(wt)
    print(b, "m", m, "runs", R, "exact", int(exact.sum()), flush=True)

for (tag, W0), a in sorted(agg.items()):
    d = np.concatenate(a["d"]); wt = np.concatenate(a["wt"])
    print(f"\n{tag} W>={W0}: m {a['m']:,} removed {a['removed']:,} ({a['removed']/a['m']:.4f}) levels {a['levels']:,} "
          f"rows/level {a['removed']/max(a['levels'],1):.2f}")
    for win, lab in zip(WIN, ["64 B line", "4 KiB page", "32 KiB L1d", "256 KiB L2"]):
        s_lv = (d <= win).mean(); s_rw = wt[d <= win].sum() / wt.sum()
        print(f"  predecessor level within {lab:10s} ({win:6d} retained ranks): levels {s_lv:.4f}  removed rows {s_rw:.4f}")
    print("  median rank distance", int(np.median(d)), " p10", int(np.percentile(d, 10)), " p90", int(np.percentile(d, 90)))
