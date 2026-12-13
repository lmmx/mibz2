"""Adversarial search for Smart LTR inputs above 3N/8 (Seat B's 08:18 reader model).

Exhaustive over endpoint-fixed raw tapes for small pair counts, then seeded
simulated annealing on single-bit flips at larger sizes. Costs are counted by
Seat B's `read` (exact replica of Seat C's smart_ltr, checked there against
upstream traces). N = 2m rows, so 3N/8 = 3m/4 and 2N/5 = 4m/5.
"""
import sys
from itertools import product
from math import exp
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
READ = MODEL["read"]
JOIN = MODEL["FAMILY"]["join_cycles"]


def cost(bits):
    return sum(READ(bits)[0].values())


def _chunk(args):
    m, hi = args
    best, arg, hist = -1, None, {}
    for center in product((0, 1), repeat=m - 3):
        bits = (1, hi, *center, 1)
        q = cost(bits)
        hist[q] = hist.get(q, 0) + 1
        if q > best:
            best, arg = q, bits
    return best, arg, hist


def exhaustive(m, pool):
    parts = pool.map(_chunk, [(m, 0), (m, 1)])
    best, arg, hist = max(parts, key=lambda p: p[0])
    total = {}
    for _, _, h in parts:
        for k, v in h.items():
            total[k] = total.get(k, 0) + v
    argmaxes = sum(v for k, v in total.items() if k == best)
    return best, "".join(map(str, arg)), argmaxes


def anneal(m, seed, steps):
    rng = Random(seed)
    bits = [1] + [rng.randrange(2) for _ in range(m - 2)] + [1]
    q = cost(bits)
    best, best_bits = q, bits[:]
    for t in range(steps):
        temp = 2.0 * (1 - t / steps) + 0.05
        j = rng.randrange(1, m - 1)
        bits[j] ^= 1
        q2 = cost(bits)
        if q2 >= q or rng.random() < exp((q2 - q) / temp):
            q = q2
            if q > best:
                best, best_bits = q, bits[:]
        else:
            bits[j] ^= 1
    return best, best_bits


def _anneal(args):
    return anneal(*args)


def main():
    exh = int(sys.argv[1]) if len(sys.argv) > 1 else 20
    with Pool() as pool:
        print("Exhaustive over endpoint-fixed raw tapes (m pairs, N = 2m rows)")
        print("m  max-Q  3m/4  max-Q-3m/4  4m/5  #argmax  first-argmax")
        for m in range(6, exh + 1):
            best, arg, count = exhaustive(m, pool)
            print(f"{m:2} {best:5} {3*m/4:6.2f} {best-3*m/4:+7.2f} {4*m/5:6.1f} {count:6}  {arg}")
        sys.stdout.flush()
        print("\nAnnealing (8 seeds each; best raw tape, then its single-cycle repair)")
        print("m  best-Q  3m/4  excess  excess/m  repaired-Q  repaired-excess  joins")
        for m, steps in ((64, 20000), (128, 20000), (256, 20000), (512, 12000), (1024, 6000)):
            res = pool.map(_anneal, [(m, 1000 * m + s, steps) for s in range(8)])
            best, bits = max(res, key=lambda r: r[0])
            fixed, flips = JOIN(bits)
            rq = cost(fixed)
            print(f"{m:5} {best:6} {3*m/4:7.1f} {best-3*m/4:+7.1f} {(best-3*m/4)/m:+.4f} {rq:6} {rq-3*m/4:+7.1f} {len(flips):4}")
            if m <= 256:
                print("   tape:", "".join(map(str, bits)))
            sys.stdout.flush()


if __name__ == "__main__":
    main()
