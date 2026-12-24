"""Fully independent recount of segment-local greedy LZ77 (no suffix arrays, no ct): bytes.find on the
segment's own prefix.  Phrase at t (segment-relative) = longest l with S[t:t+l] occurring at some s < t
(overlap allowed: haystack S[0:t+l-1]), capped at the segment end; a literal when l = 0.
Anchors: index arithmetic over records in start-row order, rooted at the record at row p (the candidate's
D-stitch rule), K = 96.  Also K = 1 on a 60 KB prefix as a sanity check against ct.greedy(ct.lpf) on the
same prefix (linear parse).        usage: python3 chk_zseg_naive.py BLOCK
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402


def greedy_naive(S):
    n = len(S)
    t = 0
    z = 0
    while t < n:
        # longest l with S[t:t+l] in S[0:t+l-1]
        lo, hi = 0, 1
        while t + hi <= n and S.find(S[t:t + hi], 0, t + hi - 1) != -1:
            lo = hi
            hi *= 2
        hi = min(hi, n - t + 1)
        while hi - lo > 1:  # lo matches, hi does not (or is past the end)
            mid = (lo + hi) // 2
            if S.find(S[t:t + mid], 0, t + mid - 1) != -1:
                lo = mid
            else:
                hi = mid
        z += 1
        t += max(1, lo)
    return z


def main(bid):
    b = B.load(bid)
    n = b.n
    LPF, _, _ = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    z = len(st)
    isa = b.isa()
    x = isa[st]
    o = np.argsort(x, kind="stable")
    idx = np.empty(z, np.int64)
    idx[o] = np.arange(z)
    r0 = int(idx[0])
    K = 96
    kk = (r0 + (np.arange(K, dtype=np.int64) * z) // K) % z
    a = np.sort(st[o[kk]])
    ends = np.append(a[1:], n)
    Tb = b.T.tobytes()
    zs = sum(greedy_naive(Tb[lo:hi]) for lo, hi in zip(a.tolist(), ends.tolist()))
    # sanity on a linear prefix: naive vs ct on the same prefix (ct needs the prefix's own sa/lcp: use the
    # segment-local machinery with one segment [0, P))
    P = 60000
    zn = greedy_naive(Tb[:P])
    rows = np.sort(isa[:P])
    sub_sa = b.sa[rows].astype(np.uint32)
    lvl = ct.sparse_table(b.lcp.astype(np.int32))
    sub_lcp = np.zeros(P, np.uint32)
    sub_lcp[1:] = ct.rmq(lvl, rows[:-1] + 1, rows[1:]).astype(np.uint32)
    LP, _, _ = ct.lpf(sub_sa, sub_lcp)
    zc = len(ct.greedy(LP)[0])
    print(json.dumps(dict(block=bid, z=z, K=K, zseg_naive=zs, zseg_over_z=zs / z,
                          prefix=P, prefix_z_naive=zn, prefix_z_ct=zc)))


if __name__ == "__main__":
    main(int(sys.argv[1]))
