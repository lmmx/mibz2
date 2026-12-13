"""One observation branch of the site-6 parent opening (2026-12-12-1100-seat-a-openings#1).

Same model as first_one.py (fair two-level class, parent-first readers, exact child leaves
with deferred parent payments), but each branch of the first query runs as its own process
with its own time limit: `python3 first6_branch.py K` for K = 0..3 (sorted observation keys).
"""
import os
import sys
import time
from pathlib import Path
from runpy import run_path

os.environ["FAIR"] = "1"
os.environ.pop("HALF", None)
HERE = Path(__file__).resolve().parent
G = run_path(str(HERE / "parent_game.py"), run_name="lib")
PARENTS, pobs, fits = G["PARENTS"], G["pobs"], G["fits"]
FIRST = int(os.environ.get("FIRST", "6"))
keys = sorted({pobs(p, FIRST) for p in PARENTS})
key = keys[int(sys.argv[1])]
members = [i for i in range(len(PARENTS)) if pobs(PARENTS[i], FIRST) == key]
paid = sum(1 << r for r in range(key[2], key[3] + 1))
t = time.time()
ok = fits(sum(1 << i for i in members), paid, frozenset({key[3] + 1}), 17)
print(f"first query site {FIRST} (floor {G['CHILD_FLOOR']}) -> observation (o_first={key[0]}, o_neighbour={key[1]}, record {key[2]}..{key[3]}): "
      f"{len(members)} parents; fits 17 more calls? {ok}  ({G['STATS']['leaves']} child leaves, {time.time()-t:.0f}s)", flush=True)
