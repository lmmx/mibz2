"""Exact minimax probe counts for Seat B's fixed-preprocessing probe model (exchange, 10 Dec 22:02).

Public: binary alphabet, n, histogram (k letters 'a'), primary rank q, stride p.
Admissible columns: binary L with that histogram whose stable LF is one n-cycle.
A probe at an eligible rank x reveals psi(x), psi^2(x), ..., psi^p(x) (psi = LF^-1, the
forward successor); the forward letters F[.] at known ranks are public from the histogram.
Eligible: q, plus every rank revealed so far. Stop when every column still consistent with the
transcript decodes rotation q to the same text. Cost = worst-case total probes (first probe
included); one strategy per public class (n, k, q, p).

Usage: python3 -B search.py [NMAX] > minimax.csv ; also prints witnesses to stderr.
"""
import sys
from functools import lru_cache
from itertools import combinations


def columns(n, k):
    for pos in combinations(range(n), k):
        L = [1] * n
        for i in pos:
            L[i] = 0
        C = [0, k]
        seen = [0, 0]
        LF = [0] * n
        for i, c in enumerate(L):
            LF[i] = C[c] + seen[c]
            seen[c] += 1
        x, steps = 0, 0
        while True:
            x = LF[x]
            steps += 1
            if x == 0:
                break
        if steps != n:
            continue
        psi = [0] * n
        for i in range(n):
            psi[LF[i]] = i
        yield tuple(L), tuple(psi)


def solve(n, k, q, p):
    F = [0] * k + [1] * (n - k)
    cols = list(columns(n, k))
    if not cols:
        return None
    texts, records = [], []
    for L, psi in cols:
        t, x = [], q
        for _ in range(n):
            t.append(F[x])
            x = psi[x]
        texts.append(tuple(t))
        rec = []
        for x in range(n):
            r, y = [], x
            for _ in range(p):
                y = psi[y]
                r.append(y)
            rec.append(tuple(r))
        records.append(rec)

    @lru_cache(maxsize=None)
    def cost(S, V):
        if len({texts[i] for i in S}) == 1:
            return 0
        i0 = next(iter(S))
        A = {q} | {y for x in V for y in records[i0][x]}
        best = None
        for x in sorted(A - set(V)):
            parts = {}
            for i in S:
                parts.setdefault(records[i][x], []).append(i)
            worst = 0
            for part in parts.values():
                c = cost(frozenset(part), tuple(sorted(V + (x,))))
                if c > worst:
                    worst = c
                if best is not None and 1 + worst >= best:
                    break
            if best is None or 1 + worst < best:
                best = 1 + worst
        assert best is not None, 'no eligible probe yet texts differ'
        return best

    S = frozenset(range(len(cols)))
    c = cost(S, ())
    return c, len(cols), len({texts[i] for i in S})


def main():
    nmax = int(sys.argv[1]) if len(sys.argv) > 1 else 10
    print('n,k,q,p,columns,texts,minimax,walk')
    for n in range(2, nmax + 1):
        for k in range(1, n):
            for q in range(n):
                for p in (1, 2):
                    r = solve(n, k, q, p)
                    if r is None:
                        continue
                    c, ncol, ntext = r
                    walk = -(-(n - 1) // p) if ntext > 1 else 0
                    print(f'{n},{k},{q},{p},{ncol},{ntext},{c},{walk}', flush=True)


if __name__ == '__main__':
    main()
