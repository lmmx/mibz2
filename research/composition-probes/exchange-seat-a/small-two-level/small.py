"""Does interleaving beat parent-first? Exact answers on smaller two-level instances
(2026-12-12-1140-seat-a-forced-19#1, by a smaller instance after the full-size search timed out).

Structure as at 11:40, scaled down: a grandparent word g of width w/2 fully offers the parent,
the parent (width w) and the child (width 2w) are fair classes (every word; site -1 known 0,
site W known 1). A query at site j discloses j and its neighbour in j's direction, pays {j} or
the double record, and offers its successor. Paid parent records r offer child target 2r+o(r).
Initially eligible: the cut 0 and the grandparent's targets (parent); the cut 0 (child).
Two exact minimaxes per instance, by iterative deepening with a sound disclosure bound (each
query discloses at most two orientations of its level):
  PF: parent-first. No child query until the parent is identified; parent payments allowed
      at any time after that (deferred payments), as in the 11:40 model.
  IL: fully interleaved. Parent and child queries in any adaptive order.
IL <= PF always. The question is whether IL < PF ever happens.
"""
import sys
import time
from functools import lru_cache
from itertools import product


def obs(word, j):
    W = len(word)
    o = lambda k: 0 if k < 0 else (1 if k >= W else word[k])
    nb = j + (1 if o(j) else -1)
    rec = [j] + ([nb] if 0 <= nb < W and o(nb) != o(j) else [])
    return (o(j), o(nb), min(rec), max(rec))


def instance(g, w):
    P = list(product((0, 1), repeat=w))
    C = list(product((0, 1), repeat=2 * w))
    PO = [[obs(p, j) for j in range(w)] for p in P]
    CO = [[obs(c, j) for j in range(2 * w)] for c in C]
    PM = [sum(1 << i for i, p in enumerate(P) if p[k]) for k in range(w)]
    CM = [sum(1 << i for i, c in enumerate(C) if c[k]) for k in range(2 * w)]
    GP = frozenset({j for j in range(w + 1) if int(g[(j // 2) % len(g)]) == j % 2} | {0})

    def split(pool, table, j):
        out = {}
        q = pool
        while q:
            lsb = q & -q
            i = lsb.bit_length() - 1
            q ^= lsb
            out[table[i][j]] = out.get(table[i][j], 0) | lsb
        return out

    def solve(mode):
        @lru_cache(maxsize=2_000_000)
        def fits(pp, cp, ppaid, psucc, ct, cpaid, csucc, d):
            pdone, cdone = pp & (pp - 1) == 0, cp & (cp - 1) == 0
            if pdone and cdone:
                return True
            if d == 0:
                return False
            cu = sum(1 for m in CM if cp & m and cp & ~m)
            pu = sum(1 for m in PM if pp & m and pp & ~m)
            if (cu + 1) // 2 + (pu + 1) // 2 > d:
                return False
            if not cdone and (mode == "IL" or pdone):
                for j in sorted(ct | csucc):
                    if j >= 2 * w or cpaid >> j & 1:
                        continue
                    gs = split(cp, CO, j)
                    useful, ok = len(gs) > 1, True
                    for (_, _, lo, hi), sub in gs.items():
                        np_ = cpaid
                        for r in range(lo, hi + 1):
                            np_ |= 1 << r
                        ns = csucc | {hi + 1}
                        useful |= ns != csucc
                        if not fits(pp, sub, ppaid, psucc, ct, np_, ns, d - 1):
                            ok = False
                            break
                    if ok and useful:
                        return True
            for j in sorted(GP | psucc):
                if j >= w or ppaid >> j & 1:
                    continue
                gs = split(pp, PO, j)
                useful, ok = len(gs) > 1, True
                for (oj, onb, lo, hi), sub in gs.items():
                    np_ = ppaid
                    nt = set(ct)
                    for r in range(lo, hi + 1):
                        np_ |= 1 << r
                        nt.add(2 * r + (oj if r == j else onb))
                    ns = psucc | {hi + 1}
                    nt = frozenset(nt)
                    useful |= ns != psucc or nt != ct
                    if not fits(sub, cp, np_, ns, nt, cpaid, csucc, d - 1):
                        ok = False
                        break
                if ok and useful:
                    return True
            return False

        start = ((1 << len(P)) - 1, (1 << len(C)) - 1, 0, frozenset(), frozenset({0}), 0, frozenset())
        d = 0
        while not fits(*start, d):
            d += 1
        return d

    return solve


if __name__ == "__main__":
    w = int(sys.argv[1])
    gs = sys.argv[2:] or ["".join(x) for x in product("01", repeat=w // 2)]
    print(f"parent width {w}, child width {2*w}: 3/4 of {3*w} sites = {9*w/4:g}")
    print("grandparent  PF  IL  IL<PF?  time")
    for g in gs:
        t = time.time()
        s = instance(g, w)
        pf, il = s("PF"), s("IL")
        print(f"{g:>10}  {pf:3} {il:3}  {'YES' if il < pf else 'no':6} {time.time()-t:5.0f}s", flush=True)
