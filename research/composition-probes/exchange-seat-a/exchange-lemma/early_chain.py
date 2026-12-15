"""A chain of early child queries before the first parent query (2026-12-12-1325-seat-a-exchange-lemma#1).

`early_chain.py FIRST K  Q1:G1 Q2:G2 ...` restricts the fair child class by the given child
queries and outcome groups (each query must be legal when made: the child cut, a successor of
a paid child record, or a target offered by the parent branch's paid record), then asks whether
the parent-first continuation from parent opening FIRST, branch K, fits the calls left
(18 - 1 - number of child queries). Exact child leaves, deferred parent payments, sound floor
(ceil of the child orientations still free / 2).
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
FIRST, K = int(sys.argv[1]), int(sys.argv[2])
chain = [tuple(int(x) for x in a.split(":")) for a in sys.argv[3:]]
keys = sorted({pobs(p, FIRST) for p in PARENTS})
key = keys[K]
members = [i for i in range(len(PARENTS)) if pobs(PARENTS[i], FIRST) == key]
ppaid = sum(1 << r for r in range(key[2], key[3] + 1))
psucc = frozenset({key[3] + 1})
ptargets = {0} | {2 * r + (key[0] if r == FIRST else key[1]) for r in range(key[2], key[3] + 1)}
CHILDREN = list(product((0, 1), repeat=16))
pool = list(range(len(CHILDREN)))
cpaid, csucc, desc = 0, set(), []
for q, gi in chain:
    assert q in ptargets | csucc and not cpaid >> q & 1, (q, sorted(ptargets | csucc))
    groups = {}
    for i in pool:
        groups.setdefault(OBSERVE(CHILDREN[i], q), []).append(i)
    gk = sorted(groups)[gi]
    pool = groups[gk]
    for r in range(gk[2], gk[3] + 1):
        cpaid |= 1 << r
    csucc.add(gk[3] + 1)
    desc.append(f"child {q} -> {gk} (of {len(groups)})")
free = sum(1 for k in range(16) if len({CHILDREN[i][k] for i in pool}) > 1)
g = G["leaf"].__wrapped__.__globals__
g["CHILD_START"] = (sum(1 << i for i in pool), cpaid, frozenset(csucc))
g["CHILD_FLOOR"] = (free + 1) // 2
budget = 18 - 1 - len(chain)
t = time.time()
ok = fits(sum(1 << i for i in members), ppaid, psucc, budget)
print(f"{'; '.join(desc)}; then parent site {FIRST} branch {K} {key}: {len(pool)} children, floor {g['CHILD_FLOOR']}; "
      f"parent-first continuation fits {budget}? {ok}  ({time.time()-t:.0f}s)", flush=True)
