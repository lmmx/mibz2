"""R7 run-signature-sources, count 2: copy ceiling of window-certified sources in a BACKWARD tour.

ANALYSIS ONLY (oracles: sa for times, lf for depth). Upper-bound model, everything optimistic:
  - decoder = backward first-return tour on Open's retained set R (visits in decreasing time; the
    mirror of Open's forward tour, same visit count m);
  - at a visited row z (time tau), candidate sources are the partners z' = z - D of the windows of W
    maximal runs that cover z's run and have an earlier equal window (nearest earlier one, as a
    Pass-1 table keeping the latest occurrence returns); up to W candidates (W probes);
  - the copy uses the ORACLE depth k = left-context agreement of z and z' (>= any certified depth,
    which is <= k); it needs sa[z'] > tau (source already written by a backward decoder);
  - usable length l = last return time <= k (the resume must be a retained row); the copy skips the
    rcnt - 1 visits strictly inside; best candidate = most skipped visits;
  - resume row, source time and certificate are FREE here.
Variants: 'free'   = any partner row may be the source (registration of copied rows free);
          'strict' = the partner must itself have been visited (not skipped), i.e. registered.
Output: one JSON line per (block, W).
"""
import sys, json, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources")
import blocks as B
from wincount import classes, prev_same, depth_pairs


def candidates(st, ln, by, W, Rrow):
    """for every retained row z: list of partner offsets from the <= W windows covering its run"""
    r = len(st)
    nw = r - W + 1
    v = (by.astype(np.uint32) << 20) | np.minimum(ln, (1 << 20) - 1).astype(np.uint32)
    K = np.stack([v[j:j + nw] for j in range(W)], axis=1)
    cls = classes(K)
    prev = prev_same(cls)
    run_of = np.repeat(np.arange(r), ln)
    zs, Ds = [], []
    ret_rows = np.flatnonzero(Rrow)
    jr = run_of[ret_rows]
    for q in range(W):                       # window starting at run j - q covers run j
        i = jr - q
        ok = (i >= 0) & (i < nw)
        ok[ok] &= prev[i[ok]] >= 0
        z = ret_rows[ok]
        ii = i[ok]
        D = st[ii] - st[prev[ii]]
        zs.append(z)
        Ds.append(D)
    return np.concatenate(zs), np.concatenate(Ds)


def run_block(bid, Ws):
    b = B.load(bid)
    st, ln, by = b.runs()
    lf = b.lf()
    R = b.open_retained()
    m = int(R.sum())
    sa = b.sa.astype(np.int64)
    rows = np.flatnonzero(R)
    order = np.argsort(-sa[rows], kind="stable")           # backward tour: decreasing time
    rows_bt = rows[order]
    t_bt = sa[rows_bt]
    vis_index_of_time = {}
    pos_of_row = np.full(b.n, -1, np.int64)
    pos_of_row[rows_bt] = np.arange(m)
    out = []
    for W in Ws:
        t0 = time.time()
        z, D = candidates(st, ln, by, W, R)
        zp = z - D
        k, rcnt, rlast = depth_pairs(b.L, lf, R, z, zp)
        later = sa[zp] > sa[z]
        skip = np.where(later, np.maximum(rcnt - 1, 0), 0)
        # best candidate per row (most skipped visits; ties: larger l)
        key = skip.astype(np.int64) * (1 << 20) + np.minimum(rlast, (1 << 20) - 1)
        o = np.lexsort((-key, z))
        first = np.ones(len(o), bool)
        first[1:] = z[o][1:] != z[o][:-1]
        best = o[first]
        bz = z[best]
        bskip = np.zeros(b.n, np.int32)
        bl = np.zeros(b.n, np.int32)
        bsrc = np.full(b.n, -1, np.int64)
        bskip[bz] = skip[best]
        bl[bz] = rlast[best]
        bsrc[bz] = zp[best]
        res = {}
        for variant in ("free", "strict"):
            visited = np.zeros(b.n, bool)
            i = 0
            skipped = copies = 0
            copied_bytes = 0
            while i < m:
                zz = rows_bt[i]
                visited[zz] = True
                s = int(bskip[zz])
                if s > 0 and (variant == "free" or visited[bsrc[zz]]):
                    copies += 1
                    skipped += s
                    copied_bytes += int(bl[zz])
                    i += s + 1
                else:
                    i += 1
            res[variant] = dict(copies=copies, skipped=skipped, skipped_per_m=round(skipped / m, 5),
                                copied_bytes=copied_bytes, mean_visits_per_copy=round(skipped / max(copies, 1), 2))
        rec = dict(block=bid, W=W, n=b.n, m=m, cand=int(len(z)), cand_rows=int(len(bz)),
                   rows_with_skip=int((bskip > 0).sum()), sum_best_skip=int(bskip.sum()),
                   free=res["free"], strict=res["strict"], secs=round(time.time() - t0, 2))
        out.append(rec)
        print(json.dumps(rec), flush=True)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1].split(",")]
    Ws = [int(a) for a in sys.argv[2].split(",")] if len(sys.argv) > 2 else [1, 2, 3, 4, 8]
    for bid in ids:
        run_block(bid, Ws)
