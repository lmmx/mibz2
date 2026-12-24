#!/usr/bin/env python3
"""Greedy LZ77 WITH an explicit trailing byte (classic (source, length, next byte) triples): p += LPF[p] + 1.
The comparator for LZ-End (both carry one explicit byte per phrase). Copy part sources = most recent earlier
occurrence (census.most_recent_source). ANALYSIS ONLY.  Usage: python3 lz77c.py ID ... -> out/lz77c.jsonl"""
import json, os, sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
import blocks as B  # noqa: E402
import ct  # noqa: E402
from census import hist_lc_dc, most_recent_source  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(HERE, 'out', 'lz77c.jsonl'), 'a') as f:
    for a in sys.argv[1:]:
        b = B.load(int(a))
        n, isa = b.n, b.isa()
        LPF, _, _ = ct.lpf(b.sa, b.lcp)
        Ll, st, cl = LPF.tolist(), [], []
        p = 0
        while p < n:
            l = min(Ll[p], n - p)
            st.append(p); cl.append(l)
            p += l + 1
        st, cl = np.array(st, np.int64), np.array(cl, np.int64)
        ln = np.minimum(cl + 1, n - st)
        cp = cl > 0
        q, _ = most_recent_source(b.sa, b.lcp, isa, st[cp], cl[cp])
        h, exc = hist_lc_dc(ln[cp], st[cp] - q)
        o = dict(id=int(a), n=n, z77c=int(len(st)), copies=int(cp.sum()), hist=h, long_excess=exc)
        f.write(json.dumps(o) + '\n'); f.flush()
        print(o['id'], 'z77c', o['z77c'], flush=True)
