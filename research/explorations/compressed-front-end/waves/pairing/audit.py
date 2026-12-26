#!/usr/bin/env python3
"""The outside audit's corrections to `mean.py`, worked out again from the same prices: the fits with an intercept, header and selectors fitted to the file, and
what a pair's second block leaves to be read back.
usage: audit.py BLOCKS PRICES   (as `mean.py`)"""
import sys, numpy as np
B = [[int(x) for x in l.split()[:7]] for l in open(sys.argv[1]) if l.split() and l.split()[0].isdigit()]
full = [b for b in B if b[3] >= 3200]; at = {b[0]: k for k, b in enumerate(full)}
P = {}
for l in open(sys.argv[2]):
    f = l.split()
    if len(f) > 3 and f[2] == 'now': P[f[0], f[1]] = int(f[3])
def fit(X, y, one):
    X, y = np.array(X, float), np.array(y, float)
    if one: X = np.c_[X, np.ones(len(X))]
    c, *_ = np.linalg.lstsq(X, y, rcond=None)
    left = [abs(y[i] - X[i] @ np.linalg.lstsq(np.delete(X, i, 0), np.delete(y, i), rcond=None)[0]) for i in range(len(y))]
    return c, max(left), np.sqrt(np.mean(np.square(left)))
mean = lambda c, X, one: np.mean([np.dot(c, list(x) + [1] * one) for x in X])
single = lambda b: [b[3], b[4]]
double = lambda a, b: [min(a[3], b[3]), abs(a[3] - b[3]), a[4] + b[4]]
ids = lambda w, r: sorted(int(n[6:]) for n, q in P if n.startswith(w) and q == r)
S, L = ids('ship-m', 'r6'), ids('lean-m', 'r6')
pairs = [(full[k], full[k + 1]) for k in range(0, len(full) - 1, 2)]
for one in (False, True):
    c, m, e = fit([single(full[at[i]]) for i in S], [P[f'ship-m{i}', 'r6'] for i in S], one)
    d, n, g = fit([double(full[at[i]], full[at[i] + 1]) for i in L], [P[f'lean-m{i}', 'r6'] for i in L], one)
    s, l = mean(c, map(single, full), one) / 1e3, mean(d, [double(*p) for p in pairs], one) / 2e3
    print(f"{'with' if one else 'no'} intercept: shipped loop {s:.1f} (left out: worst {m/1e3:.0f}, rms {e/1e3:.0f}), pair {l:.1f} a block (worst {n/1e3:.0f}, rms {g/1e3:.0f} a pair); the loop saves {s-l:.1f}")
# header and selectors: by symbols, which selectors follow
r1 = lambda w, two: (lambda c: mean(c[0], ([a[3] + b[3], 2] for a, b in pairs) if two else ([b[3], 1] for b in full), False) / (2e3 if two else 1e3))(
    fit([[full[at[i]][3] + (full[at[i] + 1][3] if two else 0), 1 + two] for i in ids(w, 'r1')], [P[f'{w}{i}', 'r1'] for i in ids(w, 'r1')], False))
a, b = r1('ship-m', False), r1('lean-m', True)
am, bm = np.mean([P[f'ship-m{i}', 'r1'] for i in S]) / 1e3, np.mean([P[f'lean-m{i}', 'r1'] for i in L]) / 2e3
print(f"header and selectors: sample mean {am:.1f} and {bm:.1f}; fitted to the file {a:.1f} and {b:.1f}: {am-bm-(a-b):.1f} less saved")
sy = lambda i: full[at[i]][3]
print(f"symbols: file {np.mean([x[3] for x in full]):.0f}, priced blocks {np.mean([sy(i) for i in S]):.0f}; unequal by {np.mean([abs(x[3]-y[3]) for x, y in pairs]):.0f} in the file, {np.mean([abs(full[at[i]][3]-full[at[i]+1][3]) for i in L]):.0f} in the priced pairs")
sec = sum(y[3] for _, y in pairs); big = [(x, y) for x, y in pairs if x[3] + y[3] + 49152 + 8 * 1621 > 262144]
print(f"second blocks' symbols: {4*sec/2**20:.1f} MiB on x4, {4*sec/64/(4*len(full)):.0f} lines a full block; of the pairs that pass 256 KiB while they are decoded ({len(big)} of {len(pairs)}): {4*sum(y[3] for _, y in big)/2**20:.1f} MiB")
for c in (10, 14, 28, 55): print(f"  at {c} cycles a line more: {sec/64/len(full)*c/1e3:.1f} thousand a full block, {sec/64/len(full)*c*0.0185/1e3:.2f} ms")
