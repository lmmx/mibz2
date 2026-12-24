#!/usr/bin/env python3
"""Independent check of R8 link-decoder-residency. Fresh blocks; oracle sa for time order only (counting).
Per block: m, single-visit, Belady OPT fully-assoc 32 KiB misses per probe for D-rank layouts e in {2,1,0.5} B,
schedules: 1 lane, K=4 lanes (4 equal tour segments interleaved round-robin, the chase_k4 shape), 12 lanes.
Also LRU fully-assoc 32K for 2 B. Plus ledger arithmetic from prices.md rows."""
import sys, json, heapq
from collections import OrderedDict
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

def opt(lines, C):
    N = len(lines); o = np.argsort(lines, kind='stable')
    nxt = np.full(N, N + 1, np.int64); same = lines[o[1:]] == lines[o[:-1]]
    nxt[o[:-1][same]] = o[1:][same]
    res = {}; heap = []; miss = 0
    for ln, nu in zip(lines.tolist(), nxt.tolist()):
        if ln in res:
            res[ln] = nu; heapq.heappush(heap, (-nu, ln)); continue
        miss += 1
        if len(res) >= C:
            while True:
                a, c = heapq.heappop(heap)
                if res.get(c) == -a: del res[c]; break
        res[ln] = nu; heapq.heappush(heap, (-nu, ln))
    return miss

def lru(lines, C):
    d = OrderedDict(); miss = 0
    for ln in lines.tolist():
        if ln in d: d.move_to_end(ln)
        else:
            miss += 1; d[ln] = 1
            if len(d) > C: d.popitem(last=False)
    return miss

def interleave(dseq, K):
    m = len(dseq); cuts = [k * m // K for k in range(K + 1)]
    segs = [dseq[cuts[k]:cuts[k + 1]] for k in range(K)]
    L = max(len(s) for s in segs); out = []
    for j in range(L):
        for s in segs:
            if j < len(s): out.append(s[j])
    return np.array(out, np.int64)

for i in map(int, sys.argv[1:]):
    b = B.load(i); keep = b.open_retained(); m = int(keep.sum())
    rows, t, lens = b.tour(keep)
    assert rows[0] == b.p and len(set(rows.tolist())) == m
    # exactness: successor from L only on 2000 rows
    psi = b.psi(); rng = np.random.default_rng(7 + i); nx = np.roll(rows, -1)
    for k in rng.choice(m, 2000, replace=False).tolist():
        x = psi[rows[k]]
        while not keep[x]: x = psi[x]
        assert x == nx[k]
    drank = np.cumsum(keep) - 1; dseq = drank[rows]
    out = dict(block=i, m=m, n=b.n)
    for K in (1, 4, 12):
        s = interleave(dseq, K)
        for e in (2.0, 1.0, 0.5):
            lines = (s * e // 64).astype(np.int64) if e >= 1 else (s // int(128)).astype(np.int64)
            out[f'opt32_K{K}_e{e}'] = opt(lines, 512) / m
        out[f'lru32_K{K}_e2.0'] = lru((s * 2 // 64).astype(np.int64), 512) / m
    print(json.dumps(out), flush=True)
