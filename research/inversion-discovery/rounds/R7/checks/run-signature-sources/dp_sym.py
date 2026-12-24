"""Check of R7 run-signature-sources: (1) greedy vs DP-optimal copy choice (free variant, an upper bound
on strict); (2) symmetric partner (nearest earlier AND nearest later equal W=1 window) vs earlier only.
ANALYSIS ONLY (oracles sa, lf). Reuses the inventor's wincount helpers unchanged."""
import sys, json, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources")
import blocks as B
from wincount import classes, prev_same, depth_pairs

def next_same(cls):
    n = len(cls); o = np.lexsort((np.arange(n), cls)); nx = np.full(n, -1, np.int64)
    same = cls[o[1:]] == cls[o[:-1]]; nx[o[:-1][same]] = o[1:][same]; return nx

def run(bid):
    t0 = time.time()
    b = B.load(bid); st, ln, by = b.runs(); lf = b.lf(); R = b.open_retained(); m = int(R.sum())
    sa = b.sa.astype(np.int64); rows = np.flatnonzero(R)
    rows_bt = rows[np.argsort(-sa[rows], kind="stable")]
    pos = np.full(b.n, -1, np.int64); pos[rows_bt] = np.arange(m)
    r = len(st); v = (by.astype(np.uint32) << 20) | np.minimum(ln, (1 << 20) - 1).astype(np.uint32)
    cls = classes(v[:, None]); run_of = np.repeat(np.arange(r), ln); jr = run_of[rows]
    out = dict(block=bid, n=b.n, m=m)
    best = {}
    for tag, P in (("prev", prev_same(cls)), ("next", next_same(cls))):
        ok = P[jr] >= 0; z = rows[ok]; zp = z - (st[jr[ok]] - st[P[jr[ok]]])
        k, rcnt, rlast = depth_pairs(b.L, lf, R, z, zp)
        skip = np.where(sa[zp] > sa[z], np.maximum(rcnt - 1, 0), 0)
        S = np.zeros(b.n, np.int64); S[z] = skip; src = np.full(b.n, -1, np.int64); src[z] = zp
        best[tag] = (S, src)
    for variant in ("prev", "sym"):
        if variant == "prev":
            S, src = best["prev"]; S2 = np.zeros_like(S); src2 = src
        else:
            S, src = best["prev"]; S2, src2 = best["next"]
        s1 = S[rows_bt]; s2 = S2[rows_bt]
        # greedy (longest of the candidates) free and strict
        for strict in (False, True):
            vis = np.zeros(b.n, bool); i = 0; sk = 0; cp = 0
            while i < m:
                zz = rows_bt[i]; vis[zz] = True
                c = []
                if S[zz] > 0 and (not strict or vis[src[zz]]): c.append(S[zz])
                if S2[zz] > 0 and (not strict or vis[src2[zz]]): c.append(S2[zz])
                if c:
                    s = max(c); sk += s; cp += 1; i += s + 1
                else:
                    i += 1
            out[f"{variant}_greedy_{'strict' if strict else 'free'}"] = round(sk / m, 4); out[f"{variant}_copies_{'strict' if strict else 'free'}"] = cp
        # DP optimum, free
        f = np.zeros(m + 2, np.int64)
        for i in range(m - 1, -1, -1):
            bst = f[i + 1]
            for s in (s1[i], s2[i]):
                if s > 0:
                    j = min(i + s + 1, m); bst = max(bst, s + f[j])
            f[i] = bst
        out[f"{variant}_dp_free"] = round(int(f[0]) / m, 4)
    out["secs"] = round(time.time() - t0, 1)
    print(json.dumps(out), flush=True)

for a in sys.argv[1].split(","):
    run(int(a))
