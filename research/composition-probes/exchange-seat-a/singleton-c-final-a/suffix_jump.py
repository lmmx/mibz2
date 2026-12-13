"""Explicit reader for the open single-c case (one c, L[n-1] = a, primary in b), after Seat C's 04:26
suffix argument. 1) Enumerate b (k_b calls); every b position is then known, P = the last one.
2) Read the a record at rank P (an a rank, see below) and follow a same-letter successors until the
last a record, whose target contains n-1. 3) Read the c record. L is then known (b, c, rest a).
Simulated with legal eligibility on every such column; checks P < n_a and the call count.
Usage: python3 -B suffix_jump.py N ..."""
import sys
from collections import Counter
from itertools import product
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'singleton-c'))
from census import bwt, runs, prepare
from probe import offers

for n in map(int, sys.argv[1:]):
    stats = Counter()
    for bits in product('ab', repeat=n - 1):
        if bits[-1] != 'a' or 'b' not in bits:
            continue
        last = bwt(''.join(bits) + 'c')
        first, rec, _, _ = prepare(last)
        na = first.count('a'); ka, kb, kc = runs(last); m = min(ka, kb)
        elig, read, calls = set(), set(), 0

        def query(x):
            global calls
            assert x in elig or calls == 0, (last, x)
            r = rec[x]
            if r not in read:
                read.add(r); calls += 1
            elig.update(offers(first, r))
            return r
        # phase 1: enumerate b from its first record (any b primary reaches every b record circularly)
        elig.add(na)
        x = na
        while True:
            lo, hi, t = query(x)
            x = hi if hi < n - 1 else na
            if rec[x] in read:
                break
        # the largest b position that is an a rank; its a occurrence must lie after the last b
        P = max(i for i, ch in enumerate(last) if ch == 'b')
        R = max((i for i, ch in enumerate(last) if ch == 'b' and i < na), default=None)
        assert R is not None, ('no b position below n_a', last)
        tail_a = sum(1 for i in range(P + 1, n) if last[i] == 'a')
        stats['P<na' if P < na else 'P>=na'] += 1
        stats['jump lands in suffix' if R >= na - tail_a else 'jump lands before suffix'] += 1
        lo, hi, t = query(R)
        while hi < na:
            lo, hi, t = query(hi)
        assert n - 1 in elig
        query(n - 1)
        ex = calls - (1 + m)
        stats[(kb - ka, ex)] += 1
        if P < na:
            stats[('P<na', kb - ka, ex)] += 1
    print(n, '(k_b - k_a, excess of this reader) and P cases:', dict(sorted(stats.items(), key=str)), flush=True)
