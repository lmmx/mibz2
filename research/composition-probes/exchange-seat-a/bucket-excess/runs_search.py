"""Targeted pair search at fixed run counts (default (3,6,3)): filter candidate columns by
per-letter run counts before the LF/record preparation. Same view test as search.py.
Usage: python3 -B runs_search.py N A B C KA KB KC"""
import sys
from collections import defaultdict
from itertools import combinations
from search import views, prepare

def runs(s):
    k = {'a': 0, 'b': 0, 'c': 0}
    for i, ch in enumerate(s):
        if i == 0 or s[i - 1] != ch:
            k[ch] += 1
    return (k['a'], k['b'], k['c'])

n, A, B, C, *K = map(int, sys.argv[1:]); K = tuple(K)
first = 'a' * A + 'b' * B + 'c' * C
cols = []
for apos in combinations(range(n), A):
    sa = set(apos)
    rest = [x for x in range(n) if x not in sa]
    for cpos in combinations(rest, C):
        sc = set(cpos)
        last = ''.join('a' if x in sa else 'c' if x in sc else 'b' for x in range(n))
        if runs(last) != K:
            continue
        data = prepare(last)
        if data is None:
            continue
        cols.append((last, data[1]))
print('columns', len(cols), flush=True)
base = sum(K) - max(K)
best = 0
for q in range(n):
    vs = [views(first, rec, q, n) for _, rec in cols]
    for c in range(n, 0, -1):
        seen = {}; hit = None
        for i, v in enumerate(vs):
            if v[c - 1] in seen:
                hit = (seen[v[c - 1]], i); break
            seen[v[c - 1]] = i
        if hit:
            ex = c + 1 - base
            if ex > best:
                best = ex
                print('excess', ex, 'q', q, cols[hit[0]][0], cols[hit[1]][0], 'calls', c + 1, 'base', base, flush=True)
            break
print('done', first, K, 'best excess', best)
