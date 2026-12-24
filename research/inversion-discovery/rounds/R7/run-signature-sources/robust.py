"""R7 run-signature-sources, count 4: robustness of the ceilings.

(a) Visit side: partner = best of the last q earlier equal windows (q probes per window, q in {1,4,16}),
    window ending at the run (W in {1,2}); oracle depth; same backward-tour greedy as greedy.py
    ('free' = unregistered sources allowed; 'strict' = source must have been visited).
(b) Construction side: retained rows y whose WHOLE backward first-return word is inside the oracle
    depth with their partner (k(y) >= w(y), w = first j >= 1 with LF^j(y) in R): rows, and word bytes
    (sum of w over them) as a share of n (all words sum to n), i.e. the share of band-path work whose
    entire path a window tree could at best mirror.
ANALYSIS ONLY (oracles sa, lf).
"""
import sys, json, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources")
import blocks as B
from wincount import classes, depth_pairs


def last_q_prev(cls, q):
    """for each window: indices of up to q nearest earlier windows of the same class (-1 padded)"""
    n = len(cls)
    o = np.lexsort((np.arange(n), cls))
    res = np.full((n, q), -1, np.int64)
    cs = cls[o]
    for d in range(1, q + 1):
        same = np.zeros(n, bool)
        same[d:] = cs[d:] == cs[:-d]
        res[o[d:][same[d:]], d - 1] = o[:-d][same[d:]]
    return res


def first_return_len(lf, R, rows, cap=1 << 16):
    w = np.zeros(len(rows), np.int64)
    act = np.arange(len(rows))
    y = rows.astype(np.int64).copy()
    for j in range(1, cap):
        y = lf[y]
        hit = R[y]
        w[act[hit]] = j
        act, y = act[~hit], y[~hit]
        if len(act) == 0:
            break
    return w


def run_block(bid, Ws, qs):
    b = B.load(bid)
    st, ln, by = b.runs()
    r = len(st)
    lf = b.lf()
    R = b.open_retained()
    m = int(R.sum())
    sa = b.sa.astype(np.int64)
    rows = np.flatnonzero(R)
    order = np.argsort(-sa[rows], kind="stable")
    rows_bt = rows[order]
    run_of = np.repeat(np.arange(r), ln)
    wret = np.zeros(b.n, np.int64)
    wret[rows] = first_return_len(lf, R, rows)
    v = (by.astype(np.uint32) << 20) | np.minimum(ln, (1 << 20) - 1).astype(np.uint32)
    out = []
    for W in Ws:
        nw = r - W + 1
        K = np.stack([v[j:j + nw] for j in range(W)], axis=1)
        cls = classes(K)
        for q in qs:
            t0 = time.time()
            P = last_q_prev(cls, q)
            jr = run_of[rows]
            i = jr - (W - 1)
            ok = i >= 0
            zs, zps = [], []
            for d in range(q):
                okd = ok.copy()
                okd[ok] &= P[i[ok], d] >= 0
                z = rows[okd]
                ip = P[i[okd], d]
                zs.append(z)
                zps.append(z - (st[i[okd]] - st[ip]))
            z = np.concatenate(zs)
            zp = np.concatenate(zps)
            k, rcnt, rlast = depth_pairs(b.L, lf, R, z, zp)
            later = sa[zp] > sa[z]
            skip = np.where(later, np.maximum(rcnt - 1, 0), 0)
            key = skip.astype(np.int64) * (1 << 20) + np.minimum(rlast, (1 << 20) - 1)
            o = np.lexsort((-key, z))
            first = np.ones(len(o), bool)
            first[1:] = z[o][1:] != z[o][:-1]
            best = o[first]
            bz = z[best]
            bskip = np.zeros(b.n, np.int32); bskip[bz] = skip[best]
            bsrc = np.full(b.n, -1, np.int64); bsrc[bz] = zp[best]
            bl = np.zeros(b.n, np.int64); bl[bz] = rlast[best]
            # construction side: best depth per row vs its backward word length
            kbest = np.zeros(b.n, np.int64)
            np.maximum.at(kbest, z, k)
            full = R & (kbest >= wret) & (wret > 0)
            res = {}
            for variant in ("free", "strict"):
                visited = np.zeros(b.n, bool)
                ii = 0; skipped = copies = cbytes = 0
                while ii < m:
                    zz = rows_bt[ii]
                    visited[zz] = True
                    s = int(bskip[zz])
                    if s > 0 and (variant == "free" or visited[bsrc[zz]]):
                        copies += 1; skipped += s; cbytes += int(bl[zz]); ii += s + 1
                    else:
                        ii += 1
                res[variant] = dict(copies=copies, skipped=skipped, copied_bytes=cbytes)
            rec = dict(block=bid, W=W, q=q, n=b.n, m=m, probes_per_window=q,
                       free=res["free"], strict=res["strict"],
                       full_word_rows=int(full.sum()), full_word_bytes=int(wret[full].sum()),
                       all_word_bytes=int(wret[rows].sum()), secs=round(time.time() - t0, 2))
            out.append(rec)
            print(json.dumps(rec), flush=True)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1].split(",")]
    for bid in ids:
        run_block(bid, [1, 2], [1, 4, 16])
