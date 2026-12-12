"""Smart LTR on the parent, then the best child reading with deferred parent payments
(2026-12-12-0210-seat-a-two-level#1, policy route).

Reader R*: read the 8-site parent with Smart LTR (full 1110 offers), which discloses p and
pays some parent records in c8 calls. Then, knowing p, read the fair 16-site child optimally
while paying any further parent records only when they help (joint.py's exact search, started
from Smart LTR's parent payments and successors). R* is a legal reader of the whole two-level
fair class, so max over p of c8(p) + J(p) is an UPPER bound on the class minimax. If it is 18,
no reader is forced into a net excess at two levels, and the 19 of 02:10 was Smart LTR's
scheduling. Memory: one worker per parent at a time, cache cleared after each search.
"""
import sys
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
J = run_path(str(HERE / "joint.py"))
GP = {j for j in range(9) if int("1110"[(j // 2) % 4]) == j % 2} | {0}


def smart_parent(p):
    """Smart LTR's tile rule on the parent: calls, paid sites mask, successor set."""
    W = len(p)
    o = lambda k: 0 if k < 0 else (1 if k >= W else p[k])
    eligible, disclosed, paid, succ, f, calls = set(GP), set(), set(), set(), 0, 0
    while f < W:
        if f + 1 < W and f + 1 not in disclosed and f + 1 in eligible and f + 1 not in paid:
            j = f + 1
        elif f in eligible and f not in paid:
            j = f
        else:
            j = f - 1
        assert j in eligible and j not in paid
        nb = j + (1 if o(j) else -1)
        rec = {j} | ({nb} if 0 <= nb < W and o(nb) != o(j) else set())
        paid |= rec; succ.add(max(rec) + 1); eligible.add(max(rec) + 1); disclosed |= {j, nb}; calls += 1
        while f in disclosed:
            f += 1
    return calls, sum(1 << r for r in paid), frozenset(succ)


def run(p):
    """Decision only: can the child phase (with deferred parent payments) finish within 18 - c8?
    Returns the child-phase budget used: 18 - c8 if it fits, else 19 - c8 if that fits."""
    c8, pmask, psucc = smart_parent(p)
    for D in (18 - c8, 19 - c8):
        if J["solve"](p, D, pmask, psucc):
            return p, c8, D
    return p, c8, None


if __name__ == "__main__":
    parents = [p for p in product((0, 1), repeat=8) if p[0] == 1]
    with Pool(int(sys.argv[1]) if len(sys.argv) > 1 else 2) as pool:
        rows = pool.map(run, parents, chunksize=1)
    tot = [(c8 + d, p, c8, d) for p, c8, d in rows]
    from collections import Counter
    print(f"R* = Smart LTR parent + exact child with deferred parent payments, over {len(rows)} parents")
    print("worst total:", max(t[0] for t in tot), " (3/4 x 24 = 18; Smart LTR alone: 19)")
    print("(parent calls, child-phase budget met: 18 - c8 or 19 - c8): count ->", dict(sorted(Counter((c8, d) for _, _, c8, d in tot).items())))
    for t, p, c8, d in sorted(tot, reverse=True)[:4]:
        print(f"  parent {''.join(map(str, p))}: {c8} + {d} = {t}")
    for w in ("11000001", "11100001"):
        r = next(x for x in tot if x[1] == tuple(map(int, w)))
        print(f"  Smart LTR's two bad parents: {w}: {r[2]} + {r[3]} = {r[0]}")
