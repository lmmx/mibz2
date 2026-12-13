"""Stronger attack on the two-ended reader V2 (twoend.py) and Smart LTR.

Seat A's 16:50 four-level climber (smart-ltr-search/twolevel.py with FROZEN=16): the bottom
sixteenth is frozen at raw 1110/1100, and one-bit, two-bit and aligned four-site block
moves act on the rest, 120 steps per free site, 4 seeds. This is the climb that pushed
Smart LTR to +12 at 1,024 pairs and +24 at 2,048. Also reports the tiled 49/128 family at
64 tiles (4,096 pairs). Raw and cycle-joined (valid) excess over 3m/4.
"""
import sys
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

HERE = Path(__file__).resolve().parent
T = run_path(str(HERE / "twoend.py"))
ex, JOIN = T["ex"], T["JOIN"]


def climb(args):
    v, m, seed = args
    rng = Random(seed)
    lo = m // 16
    bits = [int("11101100"[i % 8]) for i in range(m)]
    bits[0] = bits[-1] = 1
    q = ex(bits, v)
    for _ in range(120 * (m - lo)):
        old = bits[:]
        mv = rng.random()
        if mv < 0.4:
            j = rng.randrange(lo, m - 1); bits[j] ^= 1
        elif mv < 0.7:
            for j in rng.sample(range(lo, m - 1), 2): bits[j] ^= 1
        else:
            k = lo + 4 * rng.randrange((m - lo) // 4)
            w = rng.randrange(16)
            for i in range(4):
                if k + i < m - 1: bits[k + i] = (w >> i) & 1
        q2 = ex(bits, v)
        if q2 >= q: q = q2
        else: bits = old
    return q, ex(JOIN(bits)[0], v)


if __name__ == "__main__":
    tiled = T["TILES"]["repaired"](64)[1]
    print("tiled 49/128 at 64 tiles: " + "  ".join(f"{v} {ex(tiled, v)/len(tiled):+.5f}/pair" for v in ("smart", "V2")))
    print("Four-level climb, 120 steps/free site, 4 seeds: best raw / valid excess over 3m/4")
    with Pool() as pool:
        for m in [int(x) for x in sys.argv[1:]] or [512, 1024]:
            for v in ("V2", "smart"):
                res = pool.map(climb, [(v, m, 104729 * m + s) for s in range(4)])
                print(f"{v:6} m={m:5}  raw {max(r[0] for r in res):+6.1f}  valid {max(r[1] for r in res):+6.1f}  seeds {sorted(r[0] for r in res)}", flush=True)
