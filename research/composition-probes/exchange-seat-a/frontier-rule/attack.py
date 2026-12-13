"""Attack the frontier-first rule R* = BMBBBBBB (see rules.py) adversarially.

1. Exhaustive: every endpoint-fixed tape with 6..EXH pairs (valid columns are a subset).
2. Climb: the same non-decreasing one/two-bit and block moves as Seat A's smart-ltr-search
   climbers, maximising R*'s cost, from three starts (raw 1110/1100, all-zero, random),
   with the whole tape free and with the bottom sixteenth frozen, at a constant budget
   per site. Reports raw and cycle-joined (valid) excess over 3m/4.
Smart LTR (all-M) is climbed the same way for comparison.
"""
import sys
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

HERE = Path(__file__).resolve().parent
RULES = run_path(str(HERE / "rules.py"))
STATES = RULES["STATES"]
READ = RULES["read_rule"]
JOIN = RULES["FAMILY"]["join_cycles"]
POLICIES = {"R*": dict(zip(STATES, "BMBBBBBB")), "R1": dict(zip(STATES, "MMBMMMMM")), "Smart": dict(zip(STATES, "MMMMMMMM"))}
STEPS_PER_SITE = 60


def cost(bits, pol):
    return READ(bits, POLICIES[pol])[0]


def exhaust(args):
    m, pol, hi = args
    best = -1
    for c in product((0, 1), repeat=m - 3):
        best = max(best, cost((1, hi, *c, 1), pol))
    return best


def climb(args):
    m, pol, start, frozen, seed = args
    rng = Random(seed)
    if start == "1110/1100":
        bits = [int("11101100"[i % 8]) for i in range(m)]
    elif start == "zero":
        bits = [0] * m
    else:
        bits = [rng.randrange(2) for _ in range(m)]
    bits[0] = bits[-1] = 1
    lo = max(1, m // frozen) if frozen else 1
    q = cost(bits, pol)
    for _ in range(STEPS_PER_SITE * (m - lo)):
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
                if 0 < k + i < m - 1: bits[k + i] = (w >> i) & 1
        q2 = cost(bits, pol)
        if q2 >= q:
            q = q2
        else:
            bits = old
    return q - 3 * m / 4, cost(JOIN(bits)[0], pol) - 3 * m / 4


def r1():
    """Deeper climb of R1 (screen.py's least-attackable family-passing rule) against Smart LTR."""
    with Pool() as pool:
        print("policy  m     start      free        raw    joined")
        for m in (256, 512, 1024):
            for pol in ("R1", "Smart"):
                for start in ("1110/1100", "zero"):
                    res = pool.map(climb, [(m, pol, start, 16, 53 * m + s) for s in range(4)])
                    print(f"{pol:6} {m:5} {start:10} top 15/16 {max(r[0] for r in res):+7.1f} {max(r[1] for r in res):+7.1f}", flush=True)


def main():
    if sys.argv[1:] == ["r1"]:
        return r1()
    exh = int(sys.argv[1]) if len(sys.argv) > 1 else 18
    with Pool() as pool:
        print("Exhaustive max cost minus 3m/4 over all endpoint-fixed tapes")
        print(" m   R*      Smart")
        for m in range(6, exh + 1):
            r = [max(pool.map(exhaust, [(m, p, 0), (m, p, 1)])) - 3 * m / 4 for p in ("R*", "Smart")]
            print(f"{m:2} {r[0]:+6.2f} {r[1]:+6.2f}", flush=True)
        print(f"\nClimbs ({STEPS_PER_SITE} steps per free site): best raw / best joined excess over 3m/4")
        print("policy  m     start      free        raw    joined")
        for m in (256, 512, 1024):
            for pol in ("R*", "Smart"):
                for start in ("1110/1100", "zero", "random"):
                    for frozen in (0, 16):
                        res = pool.map(climb, [(m, pol, start, frozen, 31 * m + s) for s in range(4)])
                        raw = max(r[0] for r in res); jn = max(r[1] for r in res)
                        free = "all" if not frozen else "top 15/16"
                        print(f"{pol:6} {m:5} {start:10} {free:9} {raw:+7.1f} {jn:+7.1f}", flush=True)


if __name__ == "__main__":
    main()
