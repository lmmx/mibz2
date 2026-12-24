#!/usr/bin/env python3
"""P11.2: greedy LZ77 records (no trailing byte; literal when LPF = 0) with the MOST RECENT source of each copy,
for the consumer measurement. ANALYSIS ORACLE (sa, lcp, T): the parse is given to the consumer; only the consumer
(copy loop + settle) is priced from these records.  Output per block: OUT/<id>.rec = u32 pairs (len, dist),
dist = 0 for a literal (len = 1, byte taken from T in the dump: OUT/<id>.lit = literal bytes in order).
Validates by full reconstruction against T.  Usage: python3 lzrec.py OUTDIR ID ..."""
import sys, os
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/oracle-price-list')
import blocks as B
import ct
from census import most_recent_source

out = sys.argv[1]
for a in sys.argv[2:]:
    i = int(a)
    b = B.load(i)
    n = b.n
    LPF = ct.lpf(b.sa, b.lcp)[0]
    Ll = LPF.tolist()
    st, ln = [], []
    p = 0
    while p < n:
        l = Ll[p]
        st.append(p); ln.append(l if l > 0 else 0)
        p += l if l > 0 else 1
    st = np.array(st, np.int64); ln = np.array(ln, np.int64)
    cp = ln > 0
    q, _ = most_recent_source(b.sa, b.lcp, b.isa(), st[cp], ln[cp])
    dist = np.zeros(len(st), np.int64); dist[cp] = st[cp] - q
    L = np.where(cp, ln, 1)
    assert (dist[cp] >= 1).all()
    T = bytes(b.T)
    lit = bytes(T[s] for s in st[~cp].tolist())
    # reconstruct
    o = bytearray(n); pos = 0; li = 0
    for l, d in zip(L.tolist(), dist.tolist()):
        if d == 0:
            o[pos] = lit[li]; li += 1; pos += 1
        elif d >= l:
            o[pos:pos + l] = o[pos - d:pos - d + l]; pos += l
        else:
            for k in range(l):
                o[pos + k] = o[pos - d + k]
            pos += l
    assert pos == n and bytes(o) == T, f'block {i} reconstruction differs'
    np.stack([L, dist], 1).astype('<u4').tofile(os.path.join(out, f'{i}.rec'))
    open(os.path.join(out, f'{i}.lit'), 'wb').write(lit)
    print(i, n, len(st), int(cp.sum()), flush=True)
