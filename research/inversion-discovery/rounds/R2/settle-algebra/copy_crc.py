"""copy-decoder variant: CRC of a copied segment from prefix CRCs.  LZ77 (greedy, linear, self-referential,
nearest-in-rank maximal source) from the ORACLE sa/lcp via map/census-text/ct.py (read-only import).

For a copy [t, t+l) <- [s, s+l):  C_raw(source) = R(s+l) + R(s) * x^(8l)  (mod P), R(j) = C_raw(out[0..j)).
R is assumed FREE (conditional allowance) at every phrase boundary and, optionally, at every K-aligned
position.  An endpoint j strictly inside a phrase [u, u') costs a partial fold of min(j-u, u'-j, dist to a
K checkpoint) bytes (forward from below, or backward with an inverse power).  Overlapping copies (s+l > t)
need R beyond the cursor: counted as fully folded.  Exactness of the law is checked numerically on random
copies of each block (C_raw(T[s:s+l]) from prefix CRCs equals the direct CRC).
usage: python3 copy_crc.py OUT.jsonl ID [ID ...]
"""
from __future__ import annotations

import json
import os
import random
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blocks as B  # noqa: E402
import ct  # noqa: E402
import crcalg as A  # noqa: E402

LAMS = [2, 8, 16, 32, 64, 128, 256, 1024]
KS = [0, 4096, 1024, 256, 64, 16]


def process(i):
    t0 = time.time()
    b = B.load(i)
    n = b.n
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    src = SRC[st]
    iscopy = LPF[st] > 0
    ends = st + ln
    # exactness spot check of the range law on 200 random copies (bytes = pre-RLE1 T; law is generic)
    rnd = random.Random(i)
    Tb = b.T.tobytes()
    cidx = np.flatnonzero(iscopy & (ln >= 2))
    for k in rnd.sample(cidx.tolist(), min(200, len(cidx))):
        s, l = int(src[k]), int(ln[k])
        Rs, Re = A.crc_raw(Tb[:s]), A.crc_raw(Tb[:s + l])
        assert A.pmod(Re ^ A.clmul(Rs, A.xpow(8 * l))) == A.crc_raw(Tb[s:s + l]) == A.crc_raw(Tb[int(st[k]):int(st[k]) + l])
    rec = dict(id=i, n=n, z=int(len(st)), copies=int(iscopy.sum()))
    stl = st  # phrase starts sorted

    def partial(x):
        idx = np.searchsorted(stl, x, side="right") - 1
        u = stl[idx]
        u2 = np.where(idx + 1 < len(stl), stl[np.minimum(idx + 1, len(stl) - 1)], n)
        return np.minimum(x - u, u2 - x)

    s_ = src
    e_ = src + ln
    overlap = iscopy & (e_ > st)
    p_s = np.where(iscopy, partial(np.where(iscopy, s_, 0)), 0)
    p_e = np.where(iscopy & ~overlap, partial(np.where(iscopy & ~overlap, e_, 0)), 0)
    for lam in LAMS:
        sel = iscopy & (ln >= lam) & ~overlap
        r = dict(copies=int(sel.sum()), bytes=int(ln[sel].sum()), overlap_excluded=int((iscopy & (ln >= lam) & overlap).sum()))
        for K in KS:
            if K:
                ks = np.minimum(s_ % K, K - s_ % K)
                ke = np.minimum(e_ % K, K - e_ % K)
                ps, pe = np.minimum(p_s, ks), np.minimum(p_e, ke)
            else:
                ps, pe = p_s, p_e
            part = ps[sel] + pe[sel]
            r[f"K{K}"] = dict(partial_bytes=int(part.sum()), endpoints_at_boundary=int(((ps[sel] == 0).sum() + (pe[sel] == 0).sum())),
                              copies_partial_ge_len=int((part >= ln[sel]).sum()))
        # honest storage: R' only at boundaries of the algebraic copies themselves (>= lam) plus 0 and n;
        # an endpoint costs the distance to the nearest STORED boundary (prefix-XOR law holds for any a < j)
        bnd = np.unique(np.concatenate(([0, n], st[sel], ends[sel])))

        def near(x):
            i2 = np.searchsorted(bnd, x, side="left")
            hi = bnd[np.minimum(i2, len(bnd) - 1)]
            lo = bnd[np.maximum(i2 - 1, 0)]
            return np.minimum(np.abs(hi - x), np.abs(x - lo))
        ps2 = near(s_[sel])
        pe2 = near(e_[sel])
        r["Kself"] = dict(partial_bytes=int((ps2 + pe2).sum()), endpoints_at_boundary=int((ps2 == 0).sum() + (pe2 == 0).sum()),
                          copies_partial_ge_len=int(((ps2 + pe2) >= ln[sel]).sum()), stored=int(len(bnd)))
        rec[f"lam{lam}"] = r
    rec["sec"] = round(time.time() - t0, 1)
    return rec


if __name__ == "__main__":
    outp = sys.argv[1]
    with open(outp, "a") as f:
        for i in [int(x) for x in sys.argv[2:]]:
            r = process(i)
            f.write(json.dumps(r) + "\n")
            f.flush()
            l64 = r["lam64"]
            print(i, "z", r["z"], "copies>=64", l64["copies"], "bytes", l64["bytes"], "partial(K0)", l64["K0"]["partial_bytes"],
                  "partial(K64)", l64["K64"]["partial_bytes"], "sec", r["sec"], flush=True)
