"""One case of 'child query after the second parent move' (2026-12-12-1410-seat-a-child-first#1).

`deeper.py FIRST K A OI Q GI`: parent opening FIRST with observation branch K (a branch that
fails parent-first at 11:40), then second parent query A with outcome group OI, then (unless
Q = -1) one child query Q (legal: the child cut 0 or a target offered by the paid parent
records) with outcome group GI, then the parent-first continuation with exact child leaves and
deferred parent payments. Prints whether it fits the calls left (18 - 2 - [Q != -1]).
Sound pruning only (child floor = ceil(free child orientations / 2)).
"""
import os
import sys
import time
from itertools import product
from pathlib import Path
from runpy import run_path

os.environ["FAIR"] = "1"
HERE = Path(__file__).resolve().parent
G = run_path(str(HERE.parent / "two-level" / "parent_game.py"), run_name="lib")
OBSERVE = G["J"]["OBSERVE"]
PARENTS, pobs, fits = G["PARENTS"], G["pobs"], G["fits"]
FIRST, K, A, OI, Q, GI = (int(x) for x in sys.argv[1:7])


def parent_step(members, paid, succ, targets, j, oi):
    groups = {}
    for i in members:
        groups.setdefault(pobs(PARENTS[i], j), []).append(i)
    key = sorted(groups)[oi]
    for r in range(key[2], key[3] + 1):
        paid |= 1 << r
        targets = targets | {2 * r + (key[0] if r == j else key[1])}
    return groups[key], paid, succ | {key[3] + 1}, targets, key, len(groups)


members = list(range(len(PARENTS)))
m1, paid, succ, targets, k1, _ = parent_step(members, 0, frozenset(), frozenset({0}), FIRST, K)
assert A in (G["GP"] | succ) and not paid >> A & 1, ("A not legal", A)
m2, paid, succ, targets, k2, n2 = parent_step(m1, paid, succ, targets, A, OI)
CHILDREN = list(product((0, 1), repeat=16))
pool, cpaid, csucc, desc = list(range(len(CHILDREN))), 0, set(), "no child query"
if Q >= 0:
    assert Q in targets, (Q, sorted(targets))
    groups = {}
    for i in pool:
        groups.setdefault(OBSERVE(CHILDREN[i], Q), []).append(i)
    gk = sorted(groups)[GI]
    pool = groups[gk]
    for r in range(gk[2], gk[3] + 1):
        cpaid |= 1 << r
    csucc.add(gk[3] + 1)
    desc = f"child {Q} -> {gk}"
free = sum(1 for k in range(16) if len({CHILDREN[i][k] for i in pool}) > 1)
g = G["leaf"].__wrapped__.__globals__
g["CHILD_START"] = (None if Q < 0 else sum(1 << i for i in pool), cpaid, frozenset(csucc))
g["CHILD_FLOOR"] = (free + 1) // 2
budget = 18 - 2 - (Q >= 0)
t = time.time()
ok = len(m2) >= 1 and fits(sum(1 << i for i in m2), paid, frozenset(succ), budget)
print(f"RESULT {FIRST} {K} {A} {OI} {Q} {GI} {ok} | parent {FIRST}->{k1}, {A}->{k2} ({len(m2)} parents); {desc}; "
      f"targets {sorted(targets)}; fits {budget}? {ok} ({time.time()-t:.0f}s)", flush=True)
