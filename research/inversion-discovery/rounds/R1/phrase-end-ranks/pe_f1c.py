"""F1c: cut-sourced pair-arithmetic decoder (exact parse on the captures; ANALYSIS ORACLES sa, lcp, isa).

The decoder logs only its own cut rows (row -> time), so a copy at b may take its source only from an earlier
cut q whose row is rank-nearest to x_b among held cut rows (either side; the nearest held row on a side
maximises the lcp on that side, by the range-min property). It walks the source path [q, q + l] from the held
row x_q (psi steps) to derive the target's end row by the gap law (one select per crossing). Greedy longest
copy; literal step when no held row shares a first byte.

usage: python3 pe_f1c.py ID [ID ...] > f1c.jsonl
"""
import bisect
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402


def analyse(bid):
    t0 = time.time()
    b = B.load(bid)
    n = b.n
    isa = b.isa()
    lcp = b.lcp.astype(np.int32)
    lv = ct.sparse_table(lcp)
    xl = isa.tolist()
    st, ln, _ = b.runs()
    runid = np.repeat(np.arange(len(st)), ln)

    def rmq1(lo, hi):  # min lcp[lo..hi], lo <= hi
        j = (hi - lo + 1).bit_length() - 1
        return int(min(lv[j][lo], lv[j][hi - (1 << j) + 1]))

    held = []  # sorted held rows
    time_of = {}
    ph_b, ph_l, ph_q = [], [], []
    pos = 0
    lits = 0
    while pos < n:
        x = xl[pos]
        i = bisect.bisect_left(held, x)
        best, bq = 0, -1
        if i > 0:
            hp = held[i - 1]
            l1 = rmq1(hp + 1, x)
            if l1 > best:
                best, bq = l1, time_of[hp]
        if i < len(held):
            hs = held[i]
            l2 = rmq1(x + 1, hs)
            if l2 > best:
                best, bq = l2, time_of[hs]
        bisect.insort(held, x)
        time_of[x] = pos
        best = min(best, n - pos)
        if best >= 1:
            ph_b.append(pos)
            ph_l.append(best)
            ph_q.append(bq)
            pos += best
        else:
            lits += 1
            pos += 1
    pb, pl, pq = (np.array(a, np.int64) for a in (ph_b, ph_l, ph_q))
    # crossings along each copy (strands q+d and b+d, d = 0..l)
    L1 = pl + 1
    tot = int(L1.sum())
    ph = np.repeat(np.arange(len(pb)), L1)
    off = np.arange(tot) - np.repeat(np.cumsum(L1) - L1, L1)
    gt = isa[(pb[ph] + off) % n]
    gs = isa[(pq[ph] + off) % n]
    first = off == 0
    cross = (runid[gt] != runid[gs]) & ~first
    # union of walked source paths [q, q + l]
    dif = np.zeros(n + 2, np.int64)
    np.add.at(dif, pq, 1)
    np.add.at(dif, np.minimum(pq + pl, n - 1) + 1, -1)
    walk = int(np.count_nonzero(np.cumsum(dif)[:n] > 0))
    return dict(id=bid, n=int(n), copies=int(len(pb)), literals=lits, copied=int(pl.sum()),
                long64=int((pl >= 64).sum()), long64_bytes=int(pl[pl >= 64].sum()),
                crossings=int(cross.sum()), walk_union=walk, walk_sum=int(pl.sum()), sec=round(time.time() - t0, 1))


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
