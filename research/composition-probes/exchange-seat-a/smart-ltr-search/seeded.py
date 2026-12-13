"""Hill-climb from Seat B's 3N/8 witness (raw repeated 1110 / 1100) to try to push Smart LTR above 3N/8.

Moves: one or two random bit flips, or a flip of an aligned four-site block to another
of the 16 block words. Accept non-decreasing cost. Reports the best raw cost and its
repaired (single-cycle) cost.
"""
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))


def cost(bits):
    return sum(MODEL["read"](bits)[0].values())


def climb(args):
    m, seed, steps = args
    rng = Random(seed)
    bits, _ = MODEL["pattern"](2 * m, "1110", "1100", repair=False)
    bits = list(bits)
    q = start = cost(bits)
    for _ in range(steps):
        old = bits[:]
        move = rng.random()
        if move < 0.4:
            j = rng.randrange(1, m - 1); bits[j] ^= 1
        elif move < 0.7:
            for j in rng.sample(range(1, m - 1), 2): bits[j] ^= 1
        else:
            k = 4 * rng.randrange(m // 4)
            w = rng.randrange(16)
            for i in range(4):
                if 0 < k + i < m - 1: bits[k + i] = (w >> i) & 1
        q2 = cost(bits)
        if q2 >= q:
            q = q2
        else:
            bits = old
    fixed, flips = MODEL["FAMILY"]["join_cycles"](bits)
    return start, q, cost(fixed), len(flips)


def climb_keep(args):
    """Same climb, also returning the best raw tape (for the 'deep' run)."""
    m, seed, steps = args
    rng = Random(seed)
    bits, _ = MODEL["pattern"](2 * m, "1110", "1100", repair=False)
    bits = list(bits)
    q = cost(bits)
    for _ in range(steps):
        old = bits[:]
        move = rng.random()
        if move < 0.4:
            j = rng.randrange(1, m - 1); bits[j] ^= 1
        elif move < 0.7:
            for j in rng.sample(range(1, m - 1), 2): bits[j] ^= 1
        else:
            k = 4 * rng.randrange(m // 4)
            w = rng.randrange(16)
            for i in range(4):
                if 0 < k + i < m - 1: bits[k + i] = (w >> i) & 1
        q2 = cost(bits)
        if q2 >= q:
            q = q2
        else:
            bits = old
    fixed, flips = MODEL["FAMILY"]["join_cycles"](bits)
    return q, cost(fixed), len(flips), "".join(map(str, bits))


def deep():
    print("Deep climb: 8 seeds; m, steps, 3m/4, raw excesses per seed, best repaired excess")
    with Pool() as pool:
        for m, steps in ((64, 60000), (128, 60000), (256, 60000), (512, 40000)):
            res = pool.map(climb_keep, [(m, 991 * m + s, steps) for s in range(8)])
            ex = sorted(q - 3 * m / 4 for q, _, _, _ in res)
            best = max(res)
            print(f"{m:4} {steps:6} {3*m/4:6.0f} raw {ex} repaired-best {max(r - 3*m/4 for _, r, _, _ in res):+.1f}", flush=True)
            print("   best raw tape:", best[3], flush=True)


SIZES = ((128, 8000), (256, 6000), (512, 4000), (1024, 2500))
LONG = ((128, 40000), (256, 40000), (512, 25000), (1024, 15000), (2048, 8000))

if __name__ == "__main__":
    import sys
    if sys.argv[1:] == ["deep"]:
        deep(); sys.exit()
    if sys.argv[1:] == ["long"]:
        SIZES = LONG
    print("m  3m/4  start  best-raw(max over 4 seeds)  excess  repaired  joins")
    with Pool() as pool:
        for m, steps in SIZES:
            res = pool.map(climb, [(m, 77 * m + s, steps) for s in range(4)])
            s, q, r, j = max(res, key=lambda x: x[1])
            print(f"{m:5} {3*m/4:6.0f} {s:6} {q:6} {q-3*m/4:+6.1f} {r:6} {j:4}", flush=True)
