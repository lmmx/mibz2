#!/usr/bin/env python3
"""Sizes of exact compressed successor representations (decide whether a sub-2 B/row link form exists and what it
must decode). Mechanism inputs only (L runs + primary): retained set R, retained subcolumn L_R, thin counts.
  H0(L_R)            order-0 entropy of L_R, bits per retained row (any L_R-based form: Q[I] = select_a(L_R, j))
  EF(Q)              Elias-Fano of the 256 increasing queues Q_a: sum_a thin_a * (2 + ceil(log2(m/thin_a))) bits
  explicit           ceil(log2 m_b) bits (the smallest fixed-width successor field)
Usage: python3 entropy.py ID... > entropy.jsonl (<= 8 ids, ~1 s per block)
"""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

for i in [int(x) for x in sys.argv[1:]][:8]:
    b = B.load(i)
    keep = b.open_retained()
    LR = b.L[keep]
    m = len(LR)
    c = np.bincount(LR, minlength=256)
    c = c[c > 0]
    p = c / m
    h0 = float(-(p * np.log2(p)).sum())
    ef = float((c * (2 + np.ceil(np.log2(m / c)))).sum() / m)
    # order-1 conditional entropy of L_R given the previous retained row's byte (context in D order)
    pairs = LR[:-1].astype(np.int64) * 256 + LR[1:]
    pc = np.bincount(pairs, minlength=65536).reshape(256, 256)
    rowt = pc.sum(1, keepdims=True)
    with np.errstate(divide='ignore', invalid='ignore'):
        q = np.where(pc > 0, pc / np.maximum(rowt, 1), 1)
        h1 = float(-(pc * np.log2(q)).sum() / pc.sum())
    print(json.dumps(dict(block=i, m=m, h0_bits=h0, h1_bits=h1, ef_bits=ef, explicit_bits=int(np.ceil(np.log2(m))),
                          ef_kib=ef * m / 8 / 1024, h0_kib=h0 * m / 8 / 1024)), flush=True)
