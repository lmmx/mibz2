"""T4 certificates, from L and p only.
(a) Arena permutation g on [0,M) (map/open-structure s1.3: sigma(r) = m+LF(I^-1 r), sigma(m+j) = m+LF(j) thick,
    D(j) retained): is it a permutation, and how many cycles does it have?  (It is NOT a single M-cycle: the
    D o ... o I^-1 re-indexing splits it, so no centraliser argument applies to the arena.)
(b) Allsup's per-node phase family: parity union-find on cells of width >= 2 in decreasing width; a violated
    constraint of width w closes an odd cycle whose edges all have width >= w.  Width >= 3 => every phase
    assignment interrupts a pair in some cell (any 3 consecutive rows of a node contain one whole pair).
usage: python3 t4cert.py ID...   (<= 8 ids)"""
import json
import sys
import time

import numpy as np

import pq


def cert(i):
    t0 = time.time()
    b = pq.B.load(i)
    st, ln, by = b.runs()
    width, kind, byte, top, bot, m, thin_base, ntopdom = pq.build_arena(b.n, b.p, st, ln, by)
    N = len(width)
    cs, ce, botu, topv, pa, pb, M = pq.cells(top, bot, width)
    a = np.zeros(N, np.int64); bb = np.zeros(N, np.int64)
    for u in top:
        a[u] = pa[u]
    for u in bot:
        bb[u] = pb[u]
    w = np.array(width, np.int64)
    # (a) g[a_u + k] = b_u + k
    nz = np.flatnonzero(w > 0)
    src = np.repeat(a[nz], w[nz]); dst = np.repeat(bb[nz], w[nz])
    off = np.arange(len(src)) - np.repeat(np.cumsum(w[nz]) - w[nz], w[nz])
    g = np.empty(M, np.int64)
    g[src + off] = dst + off
    perm_ok = bool((np.bincount(g, minlength=M) == 1).all())
    gl = g.tolist()
    seen = bytearray(M)
    ncyc = 0
    longest = 0
    for s0 in range(M):
        if seen[s0]:
            continue
        ncyc += 1
        x = s0
        L = 0
        while not seen[x]:
            seen[x] = 1
            L += 1
            x = gl[x]
        longest = max(longest, L)
    res = dict(id=i, n=b.n, m=m, M=M, perm_ok=perm_ok, arena_cycles=ncyc, longest_cycle=longest)
    # (b) violated-constraint widths in Allsup's descending-width parity union-find
    cw = ce - cs
    par = ((bb[botu] ^ a[topv]) & 1).astype(np.int64)
    sel = np.flatnonzero(cw >= 2)
    od = sel[np.lexsort((cs[sel], -cw[sel]))]
    uf = pq.PUF(N)
    vw = []
    for k in od.tolist():
        if not uf.union(int(botu[k]), int(topv[k]), int(par[k])):
            vw.append(int(cw[k]))
    vw = np.array(vw, np.int64)
    res.update(constraints=int(len(od)), violated=int(len(vw)), violated_w_ge3=int((vw >= 3).sum()),
               violated_max_width=int(vw.max()) if len(vw) else 0,
               phase_family_exact_impossible=bool((vw >= 3).any()), secs=round(time.time() - t0, 2))
    return res


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]]
    assert len(ids) <= 8
    for i in ids:
        print(json.dumps(cert(i)), flush=True)
