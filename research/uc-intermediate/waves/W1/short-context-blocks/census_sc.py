"""Short-context anatomy census (E0, exact counts on captures; lcp and T are oracles used for counting only).

Per block: width classes of retained rows; lcp at thin-run heads; MTF rank of each maximal run's byte (rank 1 =
two-byte alternation); coverage of thin rows by row windows (>= 17 rows, >= 2 runs) using <= 2 / <= 3 distinct
L bytes; exactly periodic run patterns (period q <= 4, >= 3 periods; byte and width both periodic); perforated
strips (c h c h ... c with single-row holes, c-rows >= 17); L-window recurrence (a k-row L window wholly in thin
rows spanning >= 2 runs whose content also occurs at a non-overlapping row range), k = 8, 16.
Usage: python3 census_sc.py SSET train|dev > out.tsv"""
import sys
from multiprocessing import Pool
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

COLS = ["sset", "id", "n", "r", "thin_runs", "strips", "m", "w1", "w2", "w3_4", "w5_8", "w9_16",
        "lcp_head_le2", "lcp_head_le4", "lcp_head_le8", "lcp_head_p50",
        "rk1_rows", "rk2_rows", "rk3_rows", "rk4p_rows",
        "win2_rows", "win3_rows", "periodic_rows", "periodic17_rows", "perf1_rows", "perf1_runs",
        "rec8_rows", "rec16_rows"]


def mtf_ranks(by):
    lst = list(range(256)); out = np.empty(len(by), np.int32)
    for k, c in enumerate(by.tolist()):
        r = lst.index(c); out[k] = r
        if r:
            del lst[r]; lst.insert(0, c)
    return out


def windows(by, ln, K):
    """greedy left-to-right maximal windows with <= K distinct bytes; rows of thin runs in windows
    of >= 17 rows and >= 2 runs"""
    R = len(by); i = 0; cov = 0
    byl = by.tolist(); lnl = ln.tolist()
    while i < R:
        s = set(); j = i; rows = 0; thin = 0
        while j < R and (byl[j] in s or len(s) < K):
            s.add(byl[j]); rows += lnl[j]; thin += lnl[j] if lnl[j] <= 16 else 0; j += 1
        if j - i >= 2 and rows >= 17:
            cov += thin
        i = j
    return cov


def periodic(by, ln):
    key = by.astype(np.int64) * 1024 + ln
    cov = np.zeros(len(key), bool); cov17 = np.zeros(len(key), bool)
    for q in (2, 3, 4):
        eq = np.zeros(len(key), bool); eq[q:] = key[q:] == key[:-q]
        e = np.flatnonzero(np.diff(np.concatenate(([0], eq.astype(np.int8), [0]))))
        for a, z in zip(e[::2], e[1::2]):
            s = a - q
            if z - s >= 3 * q:
                cov[s:z] = True
                if ln[s:z].sum() >= 17:
                    cov17[s:z] = True
    thin = ln <= 16
    return int(ln[cov & thin].sum()), int(ln[cov17 & thin].sum())


def perforated(st, by, ln, p, H=1, MINROWS=17):
    R = len(by); i = 0; rows = runs = 0
    byl, lnl = by.tolist(), ln.tolist()
    while i < R:
        c = byl[i]; idx = [i]; j = i
        while j + 2 < R and lnl[j + 1] <= H and byl[j + 2] == c:
            j += 2; idx.append(j)
        if len(idx) >= 2 and sum(lnl[k] for k in idx) >= MINROWS:
            for k in idx:
                if lnl[k] <= 16 and not (st[k] <= p < st[k] + lnl[k]):
                    rows += lnl[k]; runs += 1
            i = j + 1
        else:
            i += 1
    return rows, runs


def recurrence(b, ks=(8, 16)):
    L = b.L.astype(np.uint64); n = b.n
    st, ln, by = b.runs()
    thinrow = np.repeat(ln <= 16, ln)
    head = np.zeros(n, np.int64); head[st] = 1
    runs_pref = np.cumsum(head)
    tpref = np.concatenate(([0], np.cumsum(~thinrow)))
    out = []
    P = np.uint64(1000003)
    for k in ks:
        h = np.zeros(n - k + 1, np.uint64)
        for j in range(k):
            h = h * P + L[j:n - k + 1 + j] + np.uint64(1)
        s = np.arange(n - k + 1)
        ok = (tpref[s + k] - tpref[s] == 0) & (runs_pref[s + k - 1] - runs_pref[s] >= 1)
        hs, ss = h[ok], s[ok]
        o = np.lexsort((ss, hs)); hs, ss = hs[o], ss[o]
        brk = np.flatnonzero(np.diff(hs)) + 1
        starts = np.concatenate(([0], brk)); ends = np.concatenate((brk, [len(hs)]))
        good = ((ends - starts) >= 2) & ((ss[ends - 1] - ss[starts]) >= k)
        memb = np.repeat(good, ends - starts)
        cov = np.zeros(n + 1, np.int64)
        np.add.at(cov, ss[memb], 1); np.add.at(cov, ss[memb] + k, -1)
        covered = np.cumsum(cov)[:n] > 0
        out.append(int((covered & thinrow).sum()))
    return out


def one(args):
    sset, i = args
    b = B.load(i, sset)
    st, ln, by = b.runs()
    thin = ln <= 16
    mask = b.open_retained(); m = int(mask.sum())
    wrow = np.repeat(ln, ln)[mask]
    wc = [int(((wrow >= lo) & (wrow <= hi)).sum()) for lo, hi in [(1, 1), (2, 2), (3, 4), (5, 8), (9, 16)]]
    hl = b.lcp[st][thin]; hw = ln[thin]
    lcpc = [int(hw[hl <= t].sum()) for t in (2, 4, 8)] + [int(np.median(np.repeat(hl, hw)))]
    rk = mtf_ranks(by)
    rkc = [int(ln[thin & (rk == 1)].sum()), int(ln[thin & (rk == 2)].sum()), int(ln[thin & (rk == 3)].sum()),
           int(ln[thin & (rk >= 4)].sum())]
    w2, w3 = windows(by, ln, 2), windows(by, ln, 3)
    pr, pr17 = periodic(by, ln)
    pf_rows, pf_runs = perforated(st, by, ln, b.p)
    rec = recurrence(b)
    return [sset, i, b.n, len(st), int(thin.sum()), int((~thin).sum()), m] + wc + lcpc + rkc + \
        [w2, w3, pr, pr17, pf_rows, pf_runs] + rec


if __name__ == "__main__":
    sset, which = sys.argv[1], sys.argv[2]
    ids = B.split(sset)[0]
    assert which in ("train", "dev")
    print("\t".join(COLS))
    with Pool(3) as p:
        for row in p.imap(one, [(sset, i) for i in ids]):
            print("\t".join(map(str, row)), flush=True)
