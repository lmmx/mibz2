#!/usr/bin/env python3
"""Sensitivity of K_class to the cache windows the candidate assumes (L1 = last 32 KiB of T in L1,
L2 = last 256 KiB in L2), and the LZSS-lambda variant (copies >= lambda, shorter phrases emitted as literal
runs). Reads out/lz77_bNNN.npz (all 233 blocks). -> out/windows.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B  # noqa: E402
HERE = os.path.dirname(os.path.abspath(__file__))
g = dict(L1=0.67, L2=1.33, L3=4.45)
cpy = [0.52, 0.72 + 3.65, 1.02 + 3.65]


def kclass(l, d, w1, w2):
    lc = np.select([l <= 16, l <= 32, l <= 64], [0, 1, 2], 3)
    dc = np.select([d <= w1, d <= w2], [0, 1], 2)
    gat = np.array([g['L1'], g['L2'], g['L3']])[dc]
    c = np.where(lc < 3, np.array(cpy + [0.0])[lc] + gat, 9.4305 + np.where(dc == 2, g['L3'] - g['L2'], 0.0))
    exc = np.maximum(l - 99.8, 0) * (l > 64) * 0.017
    return float((c + exc + 8 * 0.006).sum())


res = dict(windows={}, lzss={})
W = [(32 << 10, 256 << 10), (24 << 10, 192 << 10), (16 << 10, 128 << 10), (8 << 10, 64 << 10)]
acc = {str(w): 0.0 for w in W}
LAMS = [2, 3, 4, 5, 8, 12, 16]
lz = {lam: dict(copies=0, lit_runs=0, lit_bytes=0, copy_ns=0.0, lit_ns=0.0) for lam in LAMS}
short_bytes = {k: 0 for k in (4, 8, 16)}
for i in B.ids():
    z = np.load(os.path.join(HERE, 'out', f'lz77_b{i:03d}.npz'))
    st, ln, sr = z['st'], z['ln'], z['sr']
    cp = ln > 0
    l, d = ln[cp], (st - sr)[cp]
    for w in W:
        acc[str(w)] += kclass(l, d, *w)
    for k in short_bytes:
        short_bytes[k] += int(l[l <= k].sum())
    L = np.where(cp, ln, 1)
    for lam in LAMS:
        keep = cp & (ln >= lam)
        lzl = lz[lam]
        lzl['copies'] += int(keep.sum())
        lzl['copy_ns'] += kclass(ln[keep], (st - sr)[keep], 32 << 10, 256 << 10)
        # literal runs: maximal runs of consecutive non-kept phrases
        nk = ~keep
        if nk.any():
            startrun = nk & np.concatenate(([True], keep[:-1]))
            rid = np.cumsum(startrun) - 1
            rb = np.bincount(rid[nk], weights=L[nk])
            lzl['lit_runs'] += int(startrun.sum())
            lzl['lit_bytes'] += int(rb.sum())
            # literal run consumer: one record + copy of the bytes from the record stream
            # (<= 16 B: word_copy_le16 0.52; else le16 + 0.017 ns/B chunk32 beyond 16), source L1 (sequential)
            lzl['lit_ns'] += float((0.52 + np.maximum(rb - 16, 0) * 0.017 + 8 * 0.006 + rb * 0.006).sum())
ref = acc[str(W[0])]
res['windows'] = {f'L1={w[0] >> 10}K,L2={w[1] >> 10}K': dict(K_copies_ms=round(acc[str(w)] / 1e6, 3),
                                                        delta_ms=round((acc[str(w)] - ref) / 1e6, 3)) for w in W}
res['short_phrase_bytes'] = short_bytes
for lam in LAMS:
    v = lz[lam]
    res['lzss'][lam] = dict(copies=v['copies'], lit_runs=v['lit_runs'], lit_bytes=v['lit_bytes'],
                            records=v['copies'] + v['lit_runs'], K_copies_ms=round(v['copy_ns'] / 1e6, 3),
                            K_lit_ms=round(v['lit_ns'] / 1e6, 3), K_total_ms=round((v['copy_ns'] + v['lit_ns']) / 1e6, 3))
json.dump(res, open(os.path.join(HERE, 'out', 'windows.json'), 'w'), indent=1)
print(json.dumps(res, indent=1))
