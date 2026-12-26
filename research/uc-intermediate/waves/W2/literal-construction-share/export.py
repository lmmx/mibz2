"""Export Open's construction inputs (from the L runs and the primary row ONLY) for the E1 kernel, plus an
ORACLE map used only to check exactness.

Per block, file <dir>/bNNNN.in (u32 LE):
  n, m, p, ns, thin[256], thick[256], strips_raw[3*ns] = [from, thin_before, (w << 8) | byte] in L order
  (exactly Open's edges[..3ns] layout, Pass-1 split rule with LIMIT 16 and the primary-row split).
Per block, file <dir>/bNNNN.oracle (u32 LE), queue order (thin rows sorted by (byte, row)):
  dst[m] (R-rank of LF^k(x), the first return to R), wlen[m] (strip bytes passed), hash[m] of the spelled word in
  text order (strip bytes L[LF^(k-1)(x)] .. L[LF(x)], then L[x]): H = sum b_i * B^(len-1-i) mod 2^31-1, B = 1000003.
  Computed with b.lf() (ORACLE); the kernel never reads it except in its check.
usage: python3 export.py DIR SSET ID [ID ...]
"""
import os
import sys

import numpy as np

ROOT = __file__.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools")
import blocks as B  # noqa: E402

P = (1 << 31) - 1
HB = 1_000_003


def export(d, sset, i):
    b = B.load(i, sset)
    n, p = b.n, b.p
    st, ln, by = b.runs()
    thin = np.zeros(256, np.int64); thick = np.zeros(256, np.int64)
    strips = []
    R = np.zeros(n, bool)
    for s, w, c in zip(st.tolist(), ln.tolist(), by.tolist()):
        def piece(x, ww, keep):
            if keep:
                thin[c] += ww; R[x:x + ww] = True
            else:
                strips.extend([x, int(thin[c]), (ww << 8) | c]); thick[c] += 1
        if w > 16 and s <= p < s + w:
            if s < p:
                piece(s, p - s, False)
            piece(p, 1, True)
            if p + 1 < s + w:
                piece(p + 1, s + w - p - 1, False)
        else:
            piece(s, w, w <= 16)
    m = int(R.sum())
    hdr = np.array([n, m, p, len(strips) // 3], np.uint32)
    with open(os.path.join(d, f"b{i:04d}.in"), "wb") as f:
        hdr.tofile(f); thin.astype(np.uint32).tofile(f); thick.astype(np.uint32).tofile(f)
        np.array(strips, np.uint32).tofile(f)
    # oracle (analysis only)
    lf = b.lf(); L = b.L.astype(np.int64)
    rows = np.flatnonzero(R)
    q = rows[np.argsort(L[rows], kind="stable")]
    rrank = np.cumsum(R) - 1
    cur = lf[q].copy(); k = np.zeros(m, np.int64); h = L[q] % P; pw = np.ones(m, np.int64)
    dst = np.full(m, -1, np.int64)
    act = np.arange(m)
    while len(act):
        c = cur[act]
        done = R[c]
        dst[act[done]] = rrank[c[done]]
        act = act[~done]; c = c[~done]
        pw[act] = (pw[act] * HB) % P
        h[act] = (h[act] + L[c] * pw[act]) % P
        k[act] += 1
        cur[act] = lf[c]
    with open(os.path.join(d, f"b{i:04d}.oracle"), "wb") as f:
        dst.astype(np.uint32).tofile(f); k.astype(np.uint32).tofile(f); h.astype(np.uint32).tofile(f)
    return n, m, len(strips) // 3


if __name__ == "__main__":
    d = sys.argv[1]; sset = sys.argv[2]
    os.makedirs(d, exist_ok=True)
    tr = set(B.split(sset)[0])
    for a in sys.argv[3:]:
        i = int(a)
        assert i in tr, "TRAIN / DEV only"
        print(i, *export(d, sset, i), flush=True)
