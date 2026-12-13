"""Exact primary-seeded excess (Seat B's decide, public run counts) on columns with a fixed run vector.
Usage: python3 -B exact.py N KA KB KC [max_q_classes]"""
import sys
from collections import defaultdict
from itertools import combinations, product
from pathlib import Path
from runpy import run_path
here = Path(__file__).resolve().parents[2]
B = run_path(str(here / 'exchange-seat-b/bucket-access/check.py'))
prepare, decide = B['prepare'], B['decide']


def run_sequences(K):
    """Letter sequences with K[c] runs of c and no two equal neighbours."""
    r = sum(K)
    out = []
    def rec(seq, left):
        if len(seq) == r:
            out.append(''.join(seq)); return
        for i, c in enumerate('abc'):
            if left[i] and (not seq or seq[-1] != c):
                left[i] -= 1; seq.append(c); rec(seq, left); seq.pop(); left[i] += 1
    rec([], list(K))
    return out


def columns(n, K):
    r = sum(K)
    seqs = run_sequences(K)
    by_first = defaultdict(list)
    for cuts in combinations(range(1, n), r - 1):
        sizes = [b - a for a, b in zip((0,) + cuts, cuts + (n,))]
        for s in seqs:
            last = ''.join(c * z for c, z in zip(s, sizes))
            data = prepare(last)
            if data is None:
                continue
            by_first[data[0]].append((last, data[1]))
    return by_first


def excess(first, pool, q, K):
    base = sum(K) - max(K)
    extra = 0
    while not decide(first, pool, q, base + extra):
        extra += 1
    return extra
