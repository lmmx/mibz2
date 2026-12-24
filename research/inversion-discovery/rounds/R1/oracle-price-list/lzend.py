#!/usr/bin/env python3
"""Greedy LZ-End parse (Kreft & Navarro 2010/2013) of the linear text T. ANALYSIS ONLY (uses T).

Phrase at p = T[p .. p+l] where T[p .. p+l) is the longest prefix of T[p..] that equals T[e-l+1 .. e] for
some earlier phrase end e (not monotone in l: extension runs while ANY occurrence ending before p exists,
a prefix-closed test done by range-max over the reversed-text SA, and keeps the longest marked l) (the last byte of an earlier phrase), followed by one explicit byte T[p+l]
(the last phrase may end without one). Matching runs on the suffix array / BWT of R = reverse(T) + sentinel:
T[p..p+l) ends at e  <=>  reverse(T[p..p+l)) prefixes the R-suffix at n-1-e, and extending l by one byte
prepends T[p+l] to the R-space pattern = one backward-search step. Marked rows (phrase ends) are kept in a
sorted list; an interval is usable iff it holds a mark. The source chosen for pricing is the most recent
mark (largest e) among at most SCAN marks of the final interval (labelled heuristic for the cache class).
Self-check: every phrase's copy part is compared byte-exactly with its source.
Usage: python3 lzend.py ID [ID ...] -> out/lzend.jsonl
"""
import bisect, json, os, sys, time
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B  # noqa: E402
from census import hist_lc_dc  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
SCAN = 64


def suffix_array(s):
    """prefix doubling; s: int64 array whose last element is a unique smallest sentinel"""
    n = len(s)
    rank = s.astype(np.int64)
    idx = np.arange(n)
    k = 1
    while True:
        r2 = np.full(n, -1, np.int64)
        r2[:n - k] = rank[k:]
        key = rank * (int(rank.max()) + 2) + (r2 + 1)  # injective: r2 + 1 <= rank.max() + 1
        sa = np.argsort(key, kind='stable')
        ks = key[sa]
        nr = np.empty(n, np.int64)
        nr[sa] = np.concatenate(([0], np.cumsum(ks[1:] != ks[:-1])))
        rank = nr
        if rank.max() == n - 1:
            return sa
        k *= 2


def lzend(T):
    n = len(T)
    R = np.concatenate((T[::-1].astype(np.int64) + 1, [0]))  # R'[u] = T[n-1-u] + 1, sentinel 0 at u = n
    N = n + 1
    sa = suffix_array(R)
    isa = np.empty(N, np.int64)
    isa[sa] = np.arange(N)
    bwt = R[(sa - 1) % N]
    cnt = np.bincount(R, minlength=258)
    C = np.concatenate(([0], np.cumsum(cnt)))
    occ = {int(c): np.flatnonzero(bwt == c).tolist() for c in np.unique(bwt)}
    Cl = C.tolist()
    Tl = (T.astype(np.int64) + 1).tolist()
    isal = isa.tolist()
    marks, row_e = [], {}
    starts, lens, srcs, cls = [], [], [], []
    p = 0
    # range-max over SA(R') rows: an occurrence of the pattern ending at e <= p-1 exists iff some row of the
    # interval holds an R-suffix starting at u = n-1-e >= n-p (prefix-closed, so it bounds the extension)
    lv = [sa.astype(np.int64)]
    h = 1
    while 2 * h <= N:
        lv.append(np.maximum(lv[-1][:-h], lv[-1][h:]))
        h *= 2

    def rmq_max(lo, hi):
        k = (hi - lo).bit_length() - 1
        a, b2 = lv[k][lo], lv[k][hi - (1 << k)]
        return a if a > b2 else b2

    while p < n:
        lo, hi, l = 0, N, 0
        best, blo, bhi = 0, 0, 0
        while p + l < n:
            c = Tl[p + l]
            oc = occ.get(c)
            if oc is None:
                break
            nlo = Cl[c] + bisect.bisect_left(oc, lo)
            nhi = Cl[c] + bisect.bisect_left(oc, hi)
            if nlo >= nhi or rmq_max(nlo, nhi) < n - p:
                break
            lo, hi, l = nlo, nhi, l + 1
            j = bisect.bisect_left(marks, lo)
            if j < len(marks) and marks[j] < hi:
                best, blo, bhi = l, lo, hi
        l, lo, hi = best, blo, bhi
        if l > 0:
            j0 = bisect.bisect_left(marks, lo)
            j1 = bisect.bisect_left(marks, hi)
            e = max(row_e[marks[j]] for j in range(j0, min(j1, j0 + SCAN)))
            q = e - l + 1
        else:
            q = -1
        ln = l + 1 if p + l < n else l  # explicit trailing byte unless the text ends
        starts.append(p); lens.append(ln); srcs.append(q); cls.append(l)
        e_new = p + ln - 1
        row = isal[n - 1 - e_new]
        bisect.insort(marks, row)
        row_e[row] = e_new
        p += ln
    return np.array(starts, np.int64), np.array(lens, np.int64), np.array(srcs, np.int64), np.array(cls, np.int64)


def run(i):
    t0 = time.time()
    b = B.load(i)
    T = b.T
    st, ln, q, cl = lzend(T)  # cl = copied part (explicit byte excluded)
    bad = 0
    for s_, l_, q_ in zip(st.tolist(), cl.tolist(), q.tolist()):
        if l_ > 0 and not np.array_equal(T[s_:s_ + l_], T[q_:q_ + l_]):
            bad += 1
    cp = (cl > 0) & (q >= 0)
    h, exc = hist_lc_dc(ln[cp], st[cp] - q[cp])
    out = dict(id=i, n=b.n, z_end=int(len(st)), copies=int(cp.sum()), literal_only=int((~cp).sum()), verify_bad=bad,
               hist=h, long_excess=exc, len_ge={str(k): [int((ln >= k).sum()), int(ln[ln >= k].sum())] for k in (2, 8, 16, 64, 256)},
               secs=round(time.time() - t0, 2))
    return out


if __name__ == '__main__':
    with open(os.path.join(HERE, 'out', 'lzend.jsonl'), 'a') as f:
        for a in sys.argv[1:]:
            o = run(int(a))
            f.write(json.dumps(o) + '\n')
            f.flush()
            print(o['id'], 'z_end', o['z_end'], 'copies', o['copies'], 'bad', o['verify_bad'], 'secs', o['secs'], flush=True)
