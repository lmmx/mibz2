"""R1 periodicity-cyclic, question 2: periodic stretches / tandem repeats on Wikidata (oracle T, sa).

Build-free analysis (numpy). For each sampled block:
  * E_q[t] = (T[t] == T[t+q]) for q = 1..Q. A maximal True-run of length l starting at t0 means
    T[t0 .. t0+q+l) has period q; it is a TANDEM stretch (exponent >= 2) iff l >= q. Its COPYABLE
    destinations are [t0+q, t0+q+l): T[d] = T[d-q], an overlapping self-copy src = dst - q.
  * copyable sets for minimum copy lengths lam (a copy shorter than lam is not worth an instruction).
  * Open's visits (retained rows, LIMIT 16, in time order with their return words [t, t+len)):
    visits whose whole word lies in a copyable set are the ones a self-copy could remove.
  * run-space signature at a copyable destination d (smallest period q): delta = isa[d] - isa[d-q],
    i.e. psi^q(row(d-q)) - row(d-q). |delta| == 1 is the unit-translation ("consecutive phase rows")
    signature; same-run and thick/thin of the rows recorded too.
  * long periods (q > Q): adjacent rows x-1, x with |sa[x]-sa[x-1]| = d > Q and lcp[x] >= d give a
    tandem stretch of period d (lower bound on the tail the E_q loop misses).
Usage: python3 q2_stretches.py ID [ID ...]   (Q = 512)
"""
from __future__ import annotations

import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

Q = 512
LAMS = (1, 8, 16, 32, 64)
QB = [1, 2, 4, 8, 16, 32, 64, 128, 256, 512]  # period buckets (upper bounds)


def true_runs(E):
    e = np.concatenate(([0], E.view(np.int8), [0]))
    d = np.diff(e)
    st = np.flatnonzero(d == 1)
    en = np.flatnonzero(d == -1)
    return st, en - st


def cover(n, starts, ends):
    acc = np.zeros(n + 1, np.int32)
    if len(starts):
        np.add.at(acc, starts, 1)
        np.add.at(acc, ends, -1)
    return np.cumsum(acc[:n]) > 0


def analyse(i):
    t0 = time.time()
    b = B.load(i)
    n, T = b.n, b.T
    isa = b.isa()
    st_r, ln_r, _ = b.runs()
    run_of_row = np.repeat(np.arange(len(st_r)), ln_r)
    width_of_row = np.repeat(ln_r, ln_r)
    mask = b.open_retained()
    rows, times, lens = b.tour(mask)
    m = len(rows)

    # per-lambda copy destination intervals; stretch (whole tandem) intervals; smallest period
    dst = {lam: ([], []) for lam in LAMS}
    stretch = ([], [])
    best_q = np.zeros(n, np.int32)  # smallest tandem period covering a destination (lam = 1)
    q_bytes = np.zeros(Q + 1, np.int64)  # copyable bytes first claimed by period q (lam = 1)
    lz16 = ([], [])  # distance-q repeats (any exponent), copy >= 16 B: context only (LZ-like)
    for q in range(1, Q + 1):
        E = T[:-q] == T[q:]
        st, ln = true_runs(E)
        k = ln >= 16
        lz16[0].append(st[k] + q)
        lz16[1].append(st[k] + q + ln[k])
        tk = ln >= q
        st, ln = st[tk], ln[tk]
        if not len(st):
            continue
        stretch[0].append(st)
        stretch[1].append(st + q + ln)
        for lam in LAMS:
            kk = ln >= lam
            dst[lam][0].append(st[kk] + q)
            dst[lam][1].append(st[kk] + q + ln[kk])
        # smallest period claim (vectorised per interval via a cover of this q only)
        c = cover(n, st + q, st + q + ln)
        new = c & (best_q == 0)
        best_q[new] = q
        q_bytes[q] = int(new.sum())

    cat = lambda xs: np.concatenate(xs) if xs else np.zeros(0, np.int64)  # noqa: E731
    in_stretch = cover(n, cat(stretch[0]), cat(stretch[1]))
    cop = {lam: cover(n, cat(dst[lam][0]), cat(dst[lam][1])) for lam in LAMS}
    lzc = cover(n, cat(lz16[0]), cat(lz16[1]))

    res = dict(id=i, n=n, m=m, r=len(st_r))
    res["stretch_B"] = int(in_stretch.sum())
    for lam in LAMS:
        res[f"cop{lam}_B"] = int(cop[lam].sum())
    res["lz16_B"] = int(lzc.sum())

    # Open visits fully inside a copyable set
    for lam in LAMS + ("lz16",):
        c = lzc if lam == "lz16" else cop[lam]
        P = np.concatenate(([0], np.cumsum(c)))
        full = (P[times + lens] - P[times]) == lens
        res[f"vin{lam}"] = int(full.sum())
        res[f"vin{lam}_B"] = int(lens[full].sum())
        if lam == 1:
            full1 = full
    # thick/thin split of the copyable destinations (lam = 1): visited rows vs strip rows
    d1 = np.flatnonzero(cop[1])
    rows_d = isa[d1]
    res["cop1_rows_thin"] = int(mask[rows_d].sum())
    res["cop1_rows_thick"] = int((~mask[rows_d]).sum())
    # run-space signature: delta = row(d) - row(d - q), q the smallest tandem period
    q = best_q[d1].astype(np.int64)
    delta = isa[d1] - isa[d1 - q]
    res["sig_unit"] = int((np.abs(delta) == 1).sum())
    res["sig_samerun"] = int((run_of_row[isa[d1]] == run_of_row[isa[d1 - q]]).sum())
    # constant translation along the phase chain: delta(d) == delta(d+q) (both copyable, same q)
    d_next = d1 + q
    ok = d_next < n
    ok[ok] &= cop[1][d_next[ok]] & (best_q[d_next[ok]] == q[ok])
    dn = isa[d_next[ok]] - isa[d_next[ok] - q[ok]]
    res["sig_const_pairs"] = int(ok.sum())
    res["sig_const"] = int((dn == delta[ok]).sum())
    # visits fully inside (lam = 1): their rows' signature
    vt = times[full1]
    vq = best_q[vt].astype(np.int64)
    good = vq > 0
    vdelta = isa[vt[good]] - isa[vt[good] - vq[good]]
    res["vin1_unit"] = int((np.abs(vdelta) == 1).sum())
    res["vin1_width_le16"] = int((width_of_row[rows[full1]] <= 16).sum())
    # word-length profile of visits inside vs all
    res["vin1_meanlen"] = float(lens[full1].mean()) if full1.any() else 0.0
    res["v_meanlen"] = float(lens.mean())
    # period histogram of copyable bytes (lam = 1)
    edges = [0] + QB
    res["qhist"] = [int(q_bytes[a + 1:bb + 1].sum()) for a, bb in zip(edges[:-1], edges[1:])]
    # long-period tail via adjacent rows (oracle sa/lcp): |sa[x]-sa[x-1]| = d > Q, lcp[x] >= d
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    dd = np.abs(sa[1:] - sa[:-1])
    lc = lcp[1:]
    big = (dd > Q) & (lc >= dd)
    lo = np.minimum(sa[1:], sa[:-1])[big]
    # destinations [lo + d, lo + d + (lcp - d)) = [lo + d, lo + lcp), excluding wrap-around
    s_ = lo + dd[big]
    e_ = np.minimum(lo + lc[big], n)
    okk = s_ < e_
    longc = cover(n, s_[okk], e_[okk]) & ~cop[1]
    res["long_tail_B"] = int(longc.sum())
    res["sec"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]]
    for i in ids:
        r = analyse(i)
        print(r)
        sys.stdout.flush()
