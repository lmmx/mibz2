"""Exhaustive small-case check of gaporder.md's two-swap theorem and its D+2 test.

Written from the text's definitions only (no use of gaporder.hpp, unamb.hpp or their tables).
For each alphabet size s and length n, enumerate every primitive necklace, group by the multiset
of cyclic length-k windows for every k in 1..n+1, and check:

  A  every member of a class has the same (k-1)-prefix row intervals and the same multiset of
     last-column letters in each interval (both directions where enumerable);
  B  the class is connected by two-swap moves: two adjacent swaps of unequal letters, both inside
     rows sharing a (k-1)-prefix, passing through a two-cycle column and ending at a one-cycle one;
     every such move lands inside the class;
  C  each ambiguous member has another member at last-column Hamming distance <= 4;
  D  the brute-force shortest determining window k* equals D+2 from (i) the literal text rule
     (crossing run-boundary chords; overlap triples with the ascending/descending orientation rule)
     and (ii) the largest weight of any actual two-swap first move.
Prints one summary line per (s, n) and asserts on any failure.
"""
import sys
from collections import defaultdict
from itertools import product, permutations


def necklaces(s, n):
    seen = set()
    for w in product(range(s), repeat=n):
        rots = [w[i:] + w[:i] for i in range(n)]
        m = min(rots)
        if m != w or len(set(rots)) != n:
            continue
        yield w


def bwt(w):
    n = len(w)
    starts = sorted(range(n), key=lambda i: w[i:] + w[:i])
    L = tuple(w[(p - 1) % n] for p in starts)
    h = []
    for r in range(n - 1):
        a, b = starts[r], starts[r + 1]
        z = 0
        while z < n and w[(a + z) % n] == w[(b + z) % n]:
            z += 1
        h.append(z)
    return L, starts, h


def cycles(L):
    n = len(L)
    order = sorted(range(n), key=lambda i: (L[i], i))  # stable sort of L into F
    LF = [0] * n
    for f, i in enumerate(order):
        LF[i] = f
    seen = [False] * n
    c = 0
    for i in range(n):
        if not seen[i]:
            c += 1
            j = i
            while not seen[j]:
                seen[j] = True
                j = LF[j]
    return c


def inventory(w, k):
    n = len(w)
    ww = w * (k // n + 2)
    return tuple(sorted(ww[i:i + k] for i in range(n)))


def intervals(h, d):
    n = len(h) + 1
    out, start = [], 0
    for r in range(n - 1):
        if h[r] < d:
            out.append((start, r + 1))
            start = r + 1
    out.append((start, n))
    return out


def swap(L, i):
    L = list(L)
    L[i], L[i + 1] = L[i + 1], L[i]
    return tuple(L)


def moves(L, h, d):
    """All two-swap moves from a one-cycle column; yields (L2, weight)."""
    n = len(L)
    for i in range(n - 1):
        if h[i] < d or L[i] == L[i + 1]:
            continue
        L1 = swap(L, i)
        assert cycles(L1) == 2
        for j in range(n - 1):
            if h[j] < d or L1[j] == L1[j + 1]:
                continue
            L2 = swap(L1, j)
            if L2 != L and cycles(L2) == 1:
                yield L2, min(h[i], h[j])


def text_rule_D(L, starts, h):
    """Largest qualifying weight by gaporder.md's literal rule; -1 when none."""
    n = len(L)
    pos = starts
    best = -1
    for i in range(n - 1):
        if L[i] == L[i + 1]:
            continue
        a, b = sorted((pos[i], pos[i + 1]))
        for j in range(i + 2, n - 1):
            if L[j] == L[j + 1]:
                continue
            c, e = sorted((pos[j], pos[j + 1]))
            if (a < c < b < e) or (c < a < e < b):
                best = max(best, min(h[i], h[j]))
    for i in range(n - 2):
        x, y, z = L[i], L[i + 1], L[i + 2]
        if x == z:
            continue
        lap = sorted((i, i + 1, i + 2), key=lambda r: pos[r])
        asc = tuple(lap) in ((i, i + 1, i + 2), (i + 1, i + 2, i), (i + 2, i, i + 1))
        ok = (y != z) if asc else (x != y)
        if ok:
            best = max(best, min(h[i], h[i + 1]))
    return best


def main(s, n, enum_cap=5000):
    words = list(necklaces(s, n))
    info = {w: bwt(w) for w in words}
    kstar = {}
    stats = defaultdict(int)
    stats['necklaces'] = len(words)
    for k in range(1, n + 2):
        d = k - 1
        groups = defaultdict(list)
        for w in words:
            groups[inventory(w, k)].append(w)
        for inv, ws in groups.items():
            if len(ws) == 1:
                kstar.setdefault(ws[0], k)
                continue
            stats['classes'] += 1
            stats['members'] += len(ws)
            # A: identical intervals and multisets
            sig = None
            for w in ws:
                L, starts, h = info[w]
                iv = intervals(h, d)
                ms = tuple((lo, hi, tuple(sorted(L[lo:hi]))) for lo, hi in iv)
                assert sig is None or ms == sig, ('A', s, n, k, ws)
                sig = ms
            byL = {info[w][0]: w for w in ws}
            # A converse, where enumerable: one-cycle columns from within-interval shuffles == class
            sizes = 1
            for lo, hi, letters in sig:
                sizes *= len(set(permutations(letters))) if hi - lo <= 7 else 10**9
                if sizes > enum_cap:
                    break
            if sizes <= enum_cap:
                stats['converse'] += 1
                parts = [sorted(set(permutations(letters))) for lo, hi, letters in sig]
                ones = set()
                for choice in product(*parts):
                    col = tuple(x for p in choice for x in p)
                    if cycles(col) == 1:
                        ones.add(col)
                assert ones == set(byL), ('A-converse', s, n, k, ws)
            # B: connectivity by two-swap moves; every move stays in class
            adj = defaultdict(set)
            for w in ws:
                L, starts, h = info[w]
                for L2, wt in moves(L, h, d):
                    assert L2 in byL, ('B-escape', s, n, k, w, L2)
                    adj[w].add(byL[L2])
            seen = {ws[0]}
            stack = [ws[0]]
            while stack:
                u = stack.pop()
                for v in adj[u]:
                    if v not in seen:
                        seen.add(v)
                        stack.append(v)
            assert len(seen) == len(ws), ('B-disconnected', s, n, k, ws)
            # C: nearest alternative within Hamming 4; track sharpness
            for w in ws:
                L = info[w][0]
                dist = min(sum(a != b for a, b in zip(L, info[v][0])) for v in ws if v != w)
                assert dist <= 4, ('C', s, n, k, w)
                stats[f'nearest{dist}'] += 1
    # D: k* versus the two D+2 computations
    for w in words:
        L, starts, h = info[w]
        D1 = text_rule_D(L, starts, h)
        D2 = max((wt for _, wt in moves(L, h, 0)), default=-1)
        H1 = 1 if D1 < 0 else D1 + 2
        H2 = 1 if D2 < 0 else D2 + 2
        assert kstar[w] == H1 == H2, ('D', s, n, w, kstar[w], H1, H2)
        stats['kstar_checked'] += 1
    print(s, n, dict(sorted(stats.items())), flush=True)


if __name__ == '__main__':
    for arg in sys.argv[1:]:
        s, lo, hi = map(int, arg.split(':'))
        for n in range(lo, hi + 1):
            main(s, n)
