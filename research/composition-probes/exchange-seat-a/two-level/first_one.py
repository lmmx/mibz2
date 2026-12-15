"""Fair two-level class, strategy 'read parent site 1 first' (2026-12-12-0935-seat-a-site-zero#1).

Both halves of the fair parent class fit 18 when p[0] is known, and reading site 0 first does
not (first_zero.py). A first query at site 1 discloses site 0 as a by-product when site 1 points
left. When it points right, site 0 stays unknown and the pool mixes both halves. This checks
the reader that opens at site 1 and then plays parent_game's search on each observation branch
with 17 calls left. If every branch fits, the fair two-level minimax for parent-first readers
is <= 18.
Branches run in parallel processes (each about 1-1.5 GB).
"""
import os
import sys
import time
from multiprocessing import Pool
from pathlib import Path
from runpy import run_path

os.environ["FAIR"] = "1"
os.environ.pop("HALF", None)
HERE = Path(__file__).resolve().parent
G = run_path(str(HERE / "parent_game.py"), run_name="lib")
PARENTS, pobs, fits = G["PARENTS"], G["pobs"], G["fits"]
assert len(PARENTS) == 256
FIRST = int(os.environ.get("FIRST", "1"))  # any initially eligible parent site: 0, 1, 3, 5, 6


def branch(key):
    members = [i for i in range(len(PARENTS)) if pobs(PARENTS[i], FIRST) == key]
    oj, onb, lo, hi = key
    paid = sum(1 << r for r in range(lo, hi + 1))
    t = time.time()
    ok = fits(sum(1 << i for i in members), paid, frozenset({hi + 1}), 17)
    return key, len(members), ok, time.time() - t, G["STATS"]["leaves"]


if __name__ == "__main__":
    keys = sorted({pobs(p, FIRST) for p in PARENTS})
    with Pool(len(keys)) as pool:
        res = pool.map(branch, keys)
    for key, n, ok, t, leaves in res:
        print(f"first query site {FIRST} -> observation (o_first={key[0]}, o_neighbour={key[1]}, record {key[2]}..{key[3]}): {n} parents; "
              f"fits 17 more calls? {ok}  ({leaves} child leaves, {t:.0f}s)", flush=True)
    print(f"read-site-{FIRST}-first reader keeps every fair (parent, child) pair within 18:", all(r[2] for r in res))
