"""R7 run-signature-sources, count 1: equal record windows and what they certify.

ANALYSIS ONLY: sa, lf (from L), T are oracles used to measure depth and time positions.
A decoder has only the runs (byte, width), p, n, CRC.

For each block and window size W (records = maximal L runs, as (byte, width)):
  - exact window classes (np.unique over the W-run key rows; no hash collisions),
  - B windows = windows with an earlier equal window in row order (partner = nearest earlier one,
    which is what a Pass-1 table that keeps the latest occurrence returns),
  - rows / retained rows covered by the union of B windows,
  - per row z of a B window (partner z - D, D = row offset of the two window starts, taken from the
    window ENDING at z's run, i.e. the one Pass 1 has hashed when it reaches z's run):
      depth k(z) = number of LF steps with L[LF^j z] == L[LF^j (z-D)] (left-context agreement),
    Theorem W1 certifies k >= 1 for every row of a B window (exact); depth > 1 is only measured here.
  - MTF signature: windows equal in (MTF rank, width) vs exact (byte, width).
Output: one JSON line per (block, W).
"""
import sys, json, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B

KMAX = 4096


def mtf_ranks(bytes_seq):
    lst = list(range(256))
    out = np.empty(len(bytes_seq), np.int32)
    for i, b in enumerate(bytes_seq.tolist()):
        r = lst.index(b)
        out[i] = r
        if r:
            del lst[r]
            lst.insert(0, b)
    return out


def classes(keycols):
    """exact class id per window row of a 2-D uint array"""
    _, inv = np.unique(keycols, axis=0, return_inverse=True)
    return inv.ravel()


def prev_same(cls):
    """index of the nearest earlier window with the same class, -1 if none"""
    n = len(cls)
    o = np.lexsort((np.arange(n), cls))
    prev = np.full(n, -1, np.int64)
    same = cls[o[1:]] == cls[o[:-1]]
    prev[o[1:][same]] = o[:-1][same]
    return prev


def depth_pairs(L, lf, R, y, x):
    """k = left-context agreement of rows y and x (LF iteration), capped at KMAX.
    Also: number of retained rows met at LF^j(y), 1 <= j <= k (return times) and the last one."""
    m = len(y)
    k = np.zeros(m, np.int32)
    rcnt = np.zeros(m, np.int32)
    rlast = np.zeros(m, np.int32)
    act = np.arange(m)
    yy = y.astype(np.int64).copy()
    xx = x.astype(np.int64).copy()
    for j in range(KMAX):
        eq = L[yy] == L[xx]
        if not eq.all():
            act, yy, xx = act[eq], yy[eq], xx[eq]
        if len(act) == 0:
            break
        k[act] = j + 1
        yy = lf[yy]
        xx = lf[xx]
        ret = R[yy]
        if ret.any():
            a = act[ret]
            rcnt[a] += 1
            rlast[a] = j + 1
    return k, rcnt, rlast


def run_block(bid, Ws):
    b = B.load(bid)
    n = b.n
    st, ln, by = b.runs()
    r = len(st)
    lf = b.lf()
    R = b.open_retained()
    m = int(R.sum())
    run_of = np.repeat(np.arange(r), ln)
    lnc = np.minimum(ln, (1 << 20) - 1).astype(np.uint32)
    v = (by.astype(np.uint32) << 20) | lnc                      # exact (byte, width) key per run
    mt = mtf_ranks(by)
    vm = (mt.astype(np.uint32) << 20) | lnc                     # (MTF rank, width) key per run
    out = []
    for W in Ws:
        t0 = time.time()
        nw = r - W + 1
        K = np.stack([v[j:j + nw] for j in range(W)], axis=1)
        cls = classes(K)
        prev = prev_same(cls)
        Km = np.stack([vm[j:j + nw] for j in range(W)], axis=1)
        clsm = classes(Km)
        prevm = prev_same(clsm)
        nB = int((prev >= 0).sum())
        nBm = int((prevm >= 0).sum())
        ncls = int(cls.max() + 1)
        # union of B windows in run space: run j covered iff some window i in [j-W+1, j] has prev >= 0
        isB = (prev >= 0).astype(np.int64)
        cov_run = np.zeros(r, bool)
        # difference array over runs
        diff = np.zeros(r + 1, np.int64)
        ib = np.flatnonzero(isB)
        np.add.at(diff, ib, 1)
        np.add.at(diff, ib + W, -1)
        cov_run = np.cumsum(diff[:-1]) > 0
        cov_rows = int(ln[cov_run].sum())
        cov_ret = int(R[np.repeat(cov_run, ln)].sum())
        # certification of run j by the window ending at j (i = j - W + 1)
        j = np.arange(W - 1, r)
        i = j - W + 1
        ok = prev[i] >= 0
        jj, ii = j[ok], i[ok]
        D_run = st[ii] - st[prev[ii]]                           # row offset of the partner window
        # rows of certified runs
        rows_per = ln[jj]
        z = np.repeat(st[jj], rows_per) + (np.arange(rows_per.sum()) - np.repeat(np.cumsum(rows_per) - rows_per, rows_per))
        D = np.repeat(D_run, rows_per)
        zp = z - D
        assert (b.L[z] == b.L[zp]).all(), "Theorem W1 premise: equal L at window offset"
        cert_rows = len(z)
        ret = R[z]
        cert_ret = int(ret.sum())
        # depth for all certified rows (thin and thick), plus source-later flag for the backward decoder
        k, rcnt, rlast = depth_pairs(b.L, lf, R, z, zp)
        later = b.sa[zp] > b.sa[z]
        hist_edges = [1, 2, 4, 8, 16, 32, 64, 256, 1024, KMAX + 1]
        def hist(a):
            return [int(((a >= hist_edges[q]) & (a < hist_edges[q + 1])).sum()) for q in range(len(hist_edges) - 1)]
        rec = dict(block=bid, W=W, n=n, r=r, m=m, windows=nw, classes=ncls, B_windows=nB,
                   B_windows_mtf=nBm, cov_runs=int(cov_run.sum()), cov_rows=cov_rows, cov_ret=cov_ret,
                   cert_runs=int(ok.sum()), cert_rows=cert_rows, cert_ret=cert_ret,
                   k_hist_edges=hist_edges, k_hist_rows=hist(k), k_hist_ret=hist(k[ret]),
                   k_sum_rows=int(k.sum()), k_sum_ret=int(k[ret].sum()),
                   k_cap_rows=int((k >= KMAX).sum()),
                   ret_later=int((ret & later).sum()),
                   ret_later_skip=int((ret & later & (rcnt >= 2)).sum()),
                   ret_later_skipsum=int(np.maximum(rcnt[ret & later] - 1, 0).sum()),
                   D_abs_hist=[int(((np.abs(D_run) >= a) & (np.abs(D_run) < bnd)).sum()) for a, bnd in
                               [(1, 16), (16, 256), (256, 4096), (4096, 65536), (65536, 1 << 30)]],
                   secs=round(time.time() - t0, 2))
        out.append(rec)
        print(json.dumps(rec), flush=True)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1].split(",")]
    Ws = [int(a) for a in sys.argv[2].split(",")] if len(sys.argv) > 2 else [1, 2, 3, 4, 8]
    for bid in ids:
        run_block(bid, Ws)
