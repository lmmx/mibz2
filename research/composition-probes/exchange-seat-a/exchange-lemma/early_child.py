"""One early child query on a failing parent-first branch (2026-12-12-1235-seat-a-interleaving-small#1).

After the forced first parent query FIRST with observation branch K (11:40: no parent-first
continuation fits the 17 calls left), allow the reader ONE child query before the parent is
identified: the child cut, site 0, the only child site legal at that point (no parent record
paid yet offers a child target... the branch's own paid record may offer one, see ELIG below).
Then continue parent-first, with exact child leaves, from each child outcome with 16 calls left.
The branch is rescued by this deviation only if EVERY child outcome group fits.
One outcome group per process: `early_child.py FIRST K G`.
"""
import os
import sys
import time
from itertools import product
from pathlib import Path
from runpy import run_path

os.environ["FAIR"] = "1"
os.environ["SOUND_FLOOR"] = "1"
HERE = Path(__file__).resolve().parent
TWO = HERE.parent / "two-level"
G = run_path(str(TWO / "parent_game.py"), run_name="lib")
OBSERVE = G["J"]["OBSERVE"]
PARENTS, pobs, fits = G["PARENTS"], G["pobs"], G["fits"]
FIRST, K, GI = (int(x) for x in sys.argv[1:4])
Q = int(sys.argv[4]) if len(sys.argv) > 4 else 0  # the early child query: the cut 0 or a target offered by the branch's paid parent record
keys = sorted({pobs(p, FIRST) for p in PARENTS})
key = keys[K]
members = [i for i in range(len(PARENTS)) if pobs(PARENTS[i], FIRST) == key]
ppaid = sum(1 << r for r in range(key[2], key[3] + 1))
psucc = frozenset({key[3] + 1})
# child targets offered by the branch's paid parent record (orientations disclosed by the observation)
targets = {0} | {2 * r + (key[0] if r == FIRST else key[1]) for r in range(key[2], key[3] + 1)}
assert Q in targets, (Q, sorted(targets))
CHILDREN = list(product((0, 1), repeat=16))
groups = {}
for i, c in enumerate(CHILDREN):
    groups.setdefault(OBSERVE(c, Q), []).append(i)
gkeys = sorted(groups)
gk = gkeys[GI]
cpool = sum(1 << i for i in groups[gk])
cpaid = sum(1 << r for r in range(gk[2], gk[3] + 1))
G["CHILD_START"] = (cpool, cpaid, frozenset({gk[3] + 1}))
G["leaf"].__wrapped__.__globals__["CHILD_START"] = G["CHILD_START"]
# after the early child query at most 14 child orientations remain, so 7 calls is the sound floor
G["leaf"].__wrapped__.__globals__["CHILD_FLOOR"] = 7
t = time.time()
ok = fits(sum(1 << i for i in members), ppaid, psucc, 16)
print(f"parent site {FIRST} branch {K} {key}; early child query site {Q} (legal: {sorted(targets)}) outcome {gk} ({len(groups[gk])} children; "
      f"{len(gkeys)} outcomes): parent-first continuation fits 16? {ok}  ({time.time()-t:.0f}s)", flush=True)
