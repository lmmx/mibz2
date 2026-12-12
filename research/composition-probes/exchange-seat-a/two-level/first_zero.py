"""Fair two-level class, strategy 'read parent site 0 first' (2026-12-12-0355-seat-a-parent-game#1).

Both halves of the fair parent class (p[0] = 1 in round 17, p[0] = 0 here) fit 18 when p[0] is
known. Querying the parent cut, site 0, always discloses p[0]. This checks the reader that does
that first and then plays parent_game's search on each observation branch with 17 calls left.
If every branch fits, the fair two-level minimax for parent-first readers is <= 18.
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


def branch(key):
    members = [i for i in range(len(PARENTS)) if pobs(PARENTS[i], 0) == key]
    oj, onb, lo, hi = key
    paid = sum(1 << r for r in range(lo, hi + 1))
    t = time.time()
    ok = fits(sum(1 << i for i in members), paid, frozenset({hi + 1}), 17)
    return key, len(members), ok, time.time() - t, G["STATS"]["leaves"]


if __name__ == "__main__":
    keys = sorted({pobs(p, 0) for p in PARENTS})
    with Pool(len(keys)) as pool:
        res = pool.map(branch, keys)
    for key, n, ok, t, leaves in res:
        print(f"first query site 0 -> observation (o0, o_nb, rec {key[2]}..{key[3]}): {n} parents; "
              f"fits 17 more calls? {ok}  ({leaves} child leaves, {t:.0f}s)", flush=True)
    print("read-site-0-first reader keeps every fair (parent, child) pair within 18:", all(r[2] for r in res))
