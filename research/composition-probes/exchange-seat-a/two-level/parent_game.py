"""The parent game (2026-12-12-0240-seat-a-deferred-payments#1).

With HALF=0 the class is the 128 parents with p[0] = 0. A sub-class of the fair class, so if
no strategy fits 18 there, none fits the fair class either. With FAIR=1 the parent class is all 256 words (site 0 unknown as well): with p[0] = 1 fixed,
the reader is told site 0 and saves the call that reading it costs (the 00:50 boundary effect).

Readers that first identify the 8-site parent p (p[0] = 1, 128 words, 1110 grandparent fully
offering) with ANY adaptive sequence of parent queries, then read the fair 16-site child
optimally with deferred parent payments (joint.py's exact search started from the parent
records already paid). Does some such reader keep every (parent, child) pair within 18?
That would make the two-level fair minimax exactly <= 18; if not, every reader of this
"parent first" form needs 19 (interleaving parent identification with the child remains
outside this search).

Search: fits(ppool, paid, succ, budget). Parent queries in Smart LTR's preferred order first,
leaves = joint.solve(p, budget, paid, succ), memoised. Time-capped by the caller.
"""
import sys
import time
from functools import lru_cache
from itertools import product
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
J = run_path(str(HERE / "joint.py"))
GP = frozenset({j for j in range(9) if int("1110"[(j // 2) % 4]) == j % 2} | {0})
import os
FAIR = os.environ.get("FAIR") == "1"  # 1: parent site 0 unknown too (256 words), the fair class
HALF = os.environ.get("HALF")  # "0" or "1": restrict the fair class to parents with p[0] = HALF (a sub-class: lower bound)
PARENTS = [p for p in product((0, 1), repeat=8) if (FAIR or p[0] == 1) and (HALF is None or p[0] == int(HALF))]
CHILD_START = (None, 0, frozenset())  # (child pool, child paid, child successors) at the leaves; set by callers
STATS = {"leaves": 0, "leaf_time": 0.0}


def pobs(p, j):
    o = lambda k: 0 if k < 0 else (1 if k >= 8 else p[k])
    nb = j + (1 if o(j) else -1)
    rec = [j] + ([nb] if 0 <= nb < 8 and o(nb) != o(j) else [])
    return (o(j), o(nb), min(rec), max(rec))


# Pruning floor. The original value 10 was a heuristic. SOUND_FLOOR=1 uses 8, which is provable:
# each child query discloses at most 2 of the 16 child sites and identification needs all 16.
CHILD_FLOOR = 8 if os.environ.get("SOUND_FLOOR") == "1" else 10


@lru_cache(maxsize=None)
def leaf(i, paid, succ, budget):
    if budget < CHILD_FLOOR:
        return False
    t = time.time()
    ok = J["solve"](PARENTS[i], budget, paid, succ, *CHILD_START)
    STATS["leaves"] += 1
    STATS["leaf_time"] += time.time() - t
    return ok


def order(pool_idx, paid, succ):
    """Smart LTR's preference at the common frontier first, then the rest."""
    known = {}
    f = 0
    elig = sorted(j for j in (GP | succ) if j < 8 and not paid >> j & 1)
    pref = []
    # frontier: first site whose orientation is not yet shared by all candidates
    for k in range(8):
        if len({PARENTS[i][k] for i in pool_idx}) > 1:
            f = k
            break
    for j in (f + 1, f, f - 1):
        if j in elig and j not in pref:
            pref.append(j)
    return pref + [j for j in elig if j not in pref]


@lru_cache(maxsize=None)
def fits(pool, paid, succ, budget):
    idx = [i for i in range(len(PARENTS)) if pool >> i & 1]
    if len(idx) == 1:
        return leaf(idx[0], paid, succ, budget)
    if budget <= CHILD_FLOOR:
        return False
    for j in order(idx, paid, succ):
        groups = {}
        for i in idx:
            groups.setdefault(pobs(PARENTS[i], j), []).append(i)
        useful = len(groups) > 1
        kids = []
        for (oj, onb, lo, hi), members in groups.items():
            np_ = paid
            for r in range(lo, hi + 1):
                np_ |= 1 << r
            ns = succ | {hi + 1}
            useful |= ns != succ or np_ != paid
            kids.append((sum(1 << i for i in members), np_, frozenset(ns)))
        if not useful:
            continue
        if all(fits(sub, np_, ns, budget - 1) for sub, np_, ns in kids):
            return True
    return False


if __name__ == "__main__":
    B = int(sys.argv[1]) if len(sys.argv) > 1 else 18
    t = time.time()
    ok = fits((1 << len(PARENTS)) - 1, 0, frozenset(), B)
    print(f"parent-first readers: every (parent, child) pair within {B} calls? {ok}  "
          f"({STATS['leaves']} exact child leaves, {STATS['leaf_time']:.0f}s in leaves, {time.time()-t:.0f}s total)", flush=True)
