"""Upper bound on the two-level fair minimax via 'pay every parent pair' (2026-12-12-0135-seat-a-forced-level#1).

Reader: (1) read the 8-site parent (p[0] = 1, rest unknown; 1110 grandparent fully offering)
with an adaptive policy that must both disclose p and pay all 8 parent records, then (2) read
the 16-site child (fair class) with every parent pair offering. Its worst total is at most
A + B, where
  A = exact minimax over the 128 parent words of "disclose p and pay all 8 pairs",
  B = max over parents of Smart LTR's worst child cost with full parent offers (an upper bound
      on the child minimax).
If A + B = 18 = 3/4 x 24, the two-level fair minimax is at most 18: no forced net excess.
"""
from functools import lru_cache
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
P = run_path(str(PROBES / "exchange-seat-a/tile-window/parents.py"))
smart_paid = P["smart_paid"]
GP = {j for j in range(9) if int("1110"[(j // 2) % 4]) == j % 2} | {0}
PARENTS = [p for p in product((0, 1), repeat=8) if p[0] == 1]


def rec_of(p, j):
    o = lambda k: 0 if k < 0 else (1 if k >= 8 else p[k])
    nb = j + (1 if o(j) else -1)
    rec = {j} | ({nb} if 0 <= nb < 8 and o(nb) != o(j) else set())
    return sum(1 << r for r in rec), max(rec) + 1, (o(j), o(nb))


def parent_minimax():
    """Fewest calls, worst case over PARENTS, to identify p AND pay all 8 parent records."""
    ALL = (1 << 8) - 1

    @lru_cache(maxsize=None)
    def fits(pool, paid, succ, depth):
        idx = [i for i in range(len(PARENTS)) if pool >> i & 1]
        if len(idx) == 1 and paid == ALL:
            return True
        if depth == 0:
            return False
        for j in sorted(GP | set(succ)):
            if j >= 8 or paid >> j & 1:
                continue
            groups = {}
            for i in idx:
                r, s, ob = rec_of(PARENTS[i], j)
                groups.setdefault((r, s, ob), 0)
                groups[(r, s, ob)] |= 1 << i
            if all(fits(sub, paid | r, tuple(sorted(set(succ) | {s})), depth - 1)
                   for (r, s, _), sub in groups.items()):
                return True
        return False

    d = 0
    while not fits((1 << len(PARENTS)) - 1, 0, (), d):
        d += 1
    return d


def child_full(p):
    base16 = {j for j in range(17) if p[(j // 2) % 8] == j % 2} | {0}
    worst = failed = 0
    for c in product((0, 1), repeat=16):
        k, _ = smart_paid(c, base16)
        if k is None:
            failed += 1
        else:
            worst = max(worst, k)
    return worst, failed


if __name__ == "__main__":
    A = parent_minimax()
    print(f"A: exact minimax over {len(PARENTS)} parent words to disclose p and pay all 8 pairs = {A}  (3/4 x 8 = 6)", flush=True)
    with Pool() as pool:
        res = pool.map(child_full, PARENTS)
    B = max(r[0] for r in res)
    print(f"B: Smart LTR's worst child cost with full parent offers, max over parents = {B}  (3/4 x 16 = 12); "
          f"unreadable child words {sum(r[1] for r in res)}; parents with child worst > 12: {sum(r[0] > 12 for r in res)}")
    print(f"two-level fair minimax <= A + B = {A + B}  (3/4 x 24 = 18)")
