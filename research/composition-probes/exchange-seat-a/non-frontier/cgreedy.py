"""Seat C's non-frontier C(L)-greedy reader against Seat B's bad families and an adversarial climb.

Answers option (b) of 2026-12-11-2035-seat-a-window-coevolution#1 for the one non-frontier
reader already in the repository: `run_three_start_reader(bits, "c_greedy", C)` in
exchange-seat-c/three-start-orientation/verify.py. It picks, among all eligible unqueried
ranks, the one with the largest expected drop in the free-address optimal cost C(L) of the
unknown intervals, so it is not tied to a frontier. Every query is asserted eligible and
every bit asserted correct inside that function, so it is a legal zero-error reader.

Part 1 scores it, with Smart LTR beside it, on valid columns: the tiled 49/128 family,
repaired 1110/1100, repaired all-zero, Seat A's climbed 2,048-pair tape, and repaired random
tapes. Part 2 hill-climbs tapes against each reader (Seat A's climber) and reports raw and
cycle-joined excess over 3m/4.
"""
import sys
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
SEATC = run_path(str(PROBES / "exchange-seat-c/three-start-orientation/verify.py"))
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
TILES = run_path(str(PROBES / "exchange-seat-b/smart-ltr-tiles/check.py"))
JOIN = MODEL["FAMILY"]["join_cycles"]
C = SEATC["free_optimal_dp"](5000)
RUN = SEATC["run_three_start_reader"]


def cost(bits, reader):
    if reader == "smart":
        return sum(MODEL["read"](bits)[0].values())
    return RUN(list(bits), "c_greedy", C)[0]


def ex(bits, reader):
    return (cost(bits, reader) - 3 * len(bits) / 4)


def families(copies):
    rng = Random(20261211)
    n = 128 * copies
    out = {"tiled 49/128": TILES["repaired"](copies)[1],
           "1110/1100": MODEL["pattern"](n, "1110", "1100")[0],
           "all-zero": MODEL["pattern"](n, "0", "0")[0]}
    climbed = [int(c) for c in (PROBES / "exchange-seat-a/smart-ltr-search/twolevel-tape-2048-f16.txt").read_text().strip()]
    out["A climbed 2048"] = JOIN(climbed)[0]
    for i in range(2):
        out[f"random {i}"] = JOIN([1] + [rng.randrange(2) for _ in range(n // 2 - 2)] + [1])[0]
    return out


def climb(args):
    reader, m, start, seed, steps = args
    rng = Random(seed)
    bits = [int("11101100"[i % 8]) for i in range(m)] if start else [0] * m
    bits[0] = bits[-1] = 1
    q = ex(bits, reader)
    for _ in range(steps):
        old = bits[:]
        if rng.random() < 0.5:
            j = rng.randrange(1, m - 1); bits[j] ^= 1
        else:
            for j in rng.sample(range(1, m - 1), 2): bits[j] ^= 1
        q2 = ex(bits, reader)
        if q2 >= q: q = q2
        else: bits = old
    return q, ex(JOIN(bits)[0], reader), "".join(map(str, bits))


def main():
    part = sys.argv[1] if len(sys.argv) > 1 else "families"
    if part == "families":
        copies = int(sys.argv[2]) if len(sys.argv) > 2 else 16
        fams = families(copies)
        print(f"Part 1: excess per pair (Q - 3m/4)/m on valid columns ({copies} tiles)")
        print(f"{'family':16} {'pairs':>6} {'Smart LTR':>10} {'C(L)-greedy':>12}")
        for k, b in fams.items():
            print(f"{k:16} {len(b):6} {ex(b, 'smart')/len(b):+10.5f} {ex(b, 'cg')/len(b):+12.5f}", flush=True)
    else:
        sizes = [int(x) for x in sys.argv[2:]] or [128, 256]
        print("Part 2: climb (one/two-bit moves, 4 seeds x 2 starts, 40 steps/site): best raw / valid joined excess over 3m/4")
        with Pool() as pool:
            for m in sizes:
                for reader in ("cg", "smart"):
                    res = pool.map(climb, [(reader, m, st, 17 * m + k, 40 * m) for st in (0, 1) for k in range(4)])
                    best = max(res)
                    name = "C(L)-greedy" if reader == "cg" else "Smart LTR"
                    print(f"{name:12} m={m:5}  raw {best[0]:+6.1f}  joined {max(r[1] for r in res):+6.1f}", flush=True)
                    (Path(__file__).parent / f"climb-{reader}-{m}.txt").write_text(best[2] + "\n")


if __name__ == "__main__":
    main()
