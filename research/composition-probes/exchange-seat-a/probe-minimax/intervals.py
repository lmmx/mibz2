"""Exact minimax for Seat B's interval-probe contract (exchange, 10 Dec 22:07).

Public class: alphabet size, n, histogram, primary rank q, stride p and the exact run count r of L
(maximal runs, linear). Admissible: columns with that histogram and r whose stable LF is one
n-cycle. Records: the p-step common itinerary refinement of the LF images of L's maximal runs.
A record is (l, u, t1..tp) with psi^i(x) = ti + x - l for x in [l, u). A probe at an eligible rank
x returns the record containing x and costs one. Eligible: q, every rank of a received record's
interval [l,u) and of each translated interval [ti, ti+u-l), excluding ranks inside an already
received [l,u). Stop when all consistent columns decode rotation q identically. Worst-case total
probes, one strategy per class.

Two readers:
  full  - may query any eligible rank (other offsets of discovered intervals included);
  path  - may query only the first rank on rotation q's forward path whose successor is not
          yet known from received records (cached intervals are used at any offset along the path).
Usage: python3 -B intervals.py SIGMA NMAX > intervals-SIGMA.csv
"""
import sys
from functools import lru_cache
from itertools import product


def lf_and_runs(L, sigma):
    n = len(L)
    counts = [L.count(c) for c in range(sigma)]
    C = [sum(counts[:c]) for c in range(sigma)]
    seen = [0] * sigma
    LF = [0] * n
    for i, c in enumerate(L):
        LF[i] = C[c] + seen[c]
        seen[c] += 1
    runs, s = [], 0
    for i in range(1, n + 1):
        if i == n or L[i] != L[s]:
            runs.append((s, i))
            s = i
    return LF, runs


def records(L, sigma, p):
    n = len(L)
    LF, runs = lf_and_runs(L, sigma)
    psi = [0] * n
    for i in range(n):
        psi[LF[i]] = i
    rec_of = [0] * n                      # one-step record (run image) containing each rank
    for k, (s, e) in enumerate(runs):
        for x in range(LF[s], LF[s] + e - s):
            rec_of[x] = k
    def key(x):
        out, y = [], x
        for _ in range(p):
            out.append(rec_of[y]); y = psi[y]
        return tuple(out)
    cells, l = [], 0
    for x in range(1, n + 1):
        if x == n or key(x) != key(l):
            t, y = [], l
            for _ in range(p):
                y = psi[y]; t.append(y)
            for i in range(p):            # translation holds on the whole cell
                for z in range(l, x):
                    w = z
                    for _ in range(i + 1):
                        w = psi[w]
                    assert w == t[i] + z - l
            cells.append((l, x) + tuple(t))
            l = x
    cell_of = [None] * n
    for c in cells:
        for x in range(c[0], c[1]):
            cell_of[x] = c
    return psi, len(runs), cell_of


def one_cycle(psi):
    x, k = 0, 0
    while True:
        x = psi[x]; k += 1
        if x == 0:
            return k == len(psi)


def solve(cols, q, p, mode):
    """cols: list of (text, cell_of)."""
    n = len(cols[0][1])
    texts = [c[0] for c in cols]

    def known_succ(R):
        m = {}
        for (l, u, *t) in R:
            for x in range(l, u):
                prev = x
                for ti in t:
                    m[prev] = ti + x - l
                    prev = ti + x - l
        return m

    @lru_cache(maxsize=None)
    def cost(S, R):
        if len({texts[i] for i in S}) == 1:
            return 0
        covered = set()
        for (l, u, *t) in R:
            covered.update(range(l, u))
        if mode == 'path':
            m = known_succ(R)
            x, steps = q, 0
            while x in m and steps < n:
                x = m[x]; steps += 1
            cands = [x] if x not in covered else []
        else:
            elig = {q}
            for (l, u, *t) in R:
                elig.update(range(l, u))
                for ti in t:
                    elig.update(range(ti, ti + u - l))
            cands = sorted(elig - covered)
        best = None
        for x in cands:
            parts = {}
            for i in S:
                parts.setdefault(cols[i][1][x], []).append(i)
            worst = 0
            for rec, part in parts.items():
                c = cost(frozenset(part), tuple(sorted(R + (rec,))))
                worst = max(worst, c)
                if best is not None and 1 + worst >= best:
                    break
            if best is None or 1 + worst < best:
                best = 1 + worst
        assert best is not None, 'stuck: texts differ but nothing eligible'
        return best

    return cost(frozenset(range(len(cols))), ())


def main():
    sigma, nmax = int(sys.argv[1]), int(sys.argv[2])
    print('sigma,n,hist,q,r,p,columns,texts,full,path')
    for n in range(2, nmax + 1):
        classes = {}
        for L in product(range(sigma), repeat=n):
            if len(set(L)) < 2:
                continue
            for p in (1, 2):
                psi, r, cell_of = records(list(L), sigma, p)
                if not one_cycle(psi):
                    break
                hist = tuple(L.count(c) for c in range(sigma))
                F = [c for c in range(sigma) for _ in range(hist[c])]
                for q in range(n):
                    t, x = [], q
                    for _ in range(n):
                        t.append(F[x]); x = psi[x]
                    classes.setdefault((hist, q, r, p), []).append((tuple(t), tuple(cell_of)))
        for (hist, q, r, p), cols in sorted(classes.items()):
            ntext = len({c[0] for c in cols})
            full = solve(cols, q, p, 'full')
            path = solve(cols, q, p, 'path')
            h = '-'.join(map(str, hist))
            print(f'{sigma},{n},{h},{q},{r},{p},{len(cols)},{ntext},{full},{path}', flush=True)


if __name__ == '__main__':
    main()
