"""Exact two-level fair minimax with the parent UNKNOWN (2026-12-12-0135-seat-a-forced-level#1).

Class: parent p (8 sites, p[0] = 1, 128 words; 1110 grandparent fully offering) x child c
(16 sites, fair class: 65,536 words). Parent-record observations depend only on p and
child-record observations only on c, so every reachable candidate set is a product
Ppool x Cpool. A paid parent record also discloses the orientations it covers, so the child
targets 2q + p[q] of the paid pairs q are the same across Ppool. Both words must be identified
(full disclosure). The question is whether every pair (p, c) can be finished within D = 18
calls (3/4 x 24). two_level.py shows Smart LTR needs 19 on some pairs.
An unbounded cache was killed for memory; CACHE bounds it (default 400,000 states).
"""
import sys
import time
from functools import lru_cache
from itertools import product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
TM = run_path(str(PROBES / "exchange-seat-a/tile-minimax/tile_minimax.py"))
OBSERVE = TM["observe"]
GP = frozenset({j for j in range(9) if int("1110"[(j // 2) % 4]) == j % 2} | {0})
PARENTS = [p for p in product((0, 1), repeat=8) if p[0] == 1]
CHILDREN = list(product((0, 1), repeat=16))
COBS = [[OBSERVE(c, j) for j in range(16)] for c in CHILDREN]


def pobs(p, j):
    o = lambda k: 0 if k < 0 else (1 if k >= 8 else p[k])
    nb = j + (1 if o(j) else -1)
    rec = [j] + ([nb] if 0 <= nb < 8 and o(nb) != o(j) else [])
    return (o(j), o(nb), min(rec), max(rec))


POBS = [[pobs(p, j) for j in range(8)] for p in PARENTS]


def split(pool, obs, j):
    g = {}
    q = pool
    while q:
        lsb = q & -q
        i = lsb.bit_length() - 1
        q ^= lsb
        g[obs[i][j]] = g.get(obs[i][j], 0) | lsb
    return g


def solve(D):
    @lru_cache(maxsize=int(__import__('os').environ.get('CACHE', '400000')))
    def fits(ppool, cpool, ppaid, psucc, ctargets, cpaid, csucc, depth):
        pdone, cdone = ppool & (ppool - 1) == 0, cpool & (cpool - 1) == 0
        if pdone and cdone:
            return True
        if depth == 0:
            return False
        # child queries
        if not cdone:
            for j in sorted(ctargets | csucc):
                if j >= 16 or cpaid >> j & 1:
                    continue
                g = split(cpool, COBS, j)
                useful = len(g) > 1
                ok = True
                for (_, _, lo, hi), sub in g.items():
                    np_ = cpaid
                    for r in range(lo, hi + 1):
                        np_ |= 1 << r
                    ns = csucc | {hi + 1}
                    useful |= ns != csucc
                    if not fits(ppool, sub, ppaid, psucc, ctargets, np_, ns, depth - 1):
                        ok = False
                        break
                if ok and useful:
                    return True
        # parent queries
        for j in sorted(GP | psucc):
            if j >= 8 or ppaid >> j & 1:
                continue
            g = split(ppool, POBS, j)
            ok = True
            useful = len(g) > 1
            for (oj, onb, lo, hi), sub in g.items():
                np_ = ppaid
                newt = set(ctargets)
                for r in range(lo, hi + 1):
                    np_ |= 1 << r
                    orient = oj if r == j else onb
                    newt.add(2 * r + orient)
                ns = psucc | {hi + 1}
                nt = frozenset(newt)
                useful |= ns != psucc or nt != ctargets
                if not fits(sub, cpool, np_, ns, nt, cpaid, csucc, depth - 1):
                    ok = False
                    break
            if ok and useful:
                return True
        return False

    return fits((1 << len(PARENTS)) - 1, (1 << len(CHILDREN)) - 1, 0, frozenset(), frozenset({0}), 0, frozenset(), D)


if __name__ == "__main__":
    for D in [int(x) for x in sys.argv[1:]] or [18]:
        t = time.time()
        print(f"two-level fair class ({len(PARENTS)} x {len(CHILDREN)} words): every pair within {D} calls? {solve(D)}  ({time.time()-t:.0f}s)", flush=True)
