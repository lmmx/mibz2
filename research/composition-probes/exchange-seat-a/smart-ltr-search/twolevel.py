"""Joint climb on the top two dyadic levels of Smart LTR with a constant budget per site.

Follows levelwise.py (which showed that freezing an already-expensive parent pushes each
new top level below 3L/4). Here the bottom quarter [0, m/4) is frozen at raw repeated
1110 / 1100 (Seat B's 3N/8 witness, which is at most a call or two from 3/4 per pair) and the
climb acts on [m/4, m): the parent level and the top level together, so it can trade a
cheap parent for an expensive top. Budget: STEPS_PER_SITE * (3m/4) steps per seed.
If the best total excess grows roughly in proportion to m, Smart LTR's leading constant
exceeds 3/8; if it stays a few calls, the two-level trade is O(1).
"""
import sys
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
READ = MODEL["read"]
JOIN = MODEL["FAMILY"]["join_cycles"]
STEPS_PER_SITE = int(sys.argv[1]) if len(sys.argv) > 1 else 120
SEEDS = 4
SIZES = tuple(int(x) for x in sys.argv[2:]) or (128, 256, 512, 1024)
# FROZEN=d freezes [0, m/d); d=4 is the two-level climb, d=16 lets four levels trade.
FROZEN = int(__import__("os").environ.get("FROZEN", "4"))


def levels(bits):
    m = len(bits)
    _, log = READ(bits, trace=True)
    par = top = 0
    for _, r, _, _ in log:
        j = r if r < m else r - m
        top += j >= m // 2
        par += m // 4 <= j < m // 2
    return len(log), par, top


def climb(args):
    m, seed, steps = args
    rng = Random(seed)
    lo = m // FROZEN
    bits = [int("11101100"[i % 8]) for i in range(m)]
    bits[0] = bits[-1] = 1
    q = levels(bits)[0]
    for _ in range(steps):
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
        q2 = levels(bits)[0]
        if q2 >= q:
            q = q2
        else:
            bits = old
    return q, bits


def main():
    print(f"steps per climbed site: {STEPS_PER_SITE}; {SEEDS} seeds; frozen bottom 1/{FROZEN} = raw 1110/1100")
    print("     m   Q-3m/4  parent-3L/8  top-3L/4  per-seed Q-3m/4     | repaired Q-3m/4  parent  top  joins")
    with Pool() as pool:
        for m in SIZES:
            res = pool.map(climb, [(m, 104729 * m + s, STEPS_PER_SITE * (m - m // FROZEN)) for s in range(SEEDS)])
            q, bits = max(res, key=lambda r: r[0])
            _, par, top = levels(bits)
            fixed, flips = JOIN(bits)
            rq, rpar, rtop = levels(fixed)
            seeds = sorted(r[0] - 3 * m / 4 for r in res)
            print(f"{m:6} {q-3*m/4:+8.2f} {par-3*m/16:+11.2f} {top-3*m/8:+9.2f}  {seeds}  |"
                  f" {rq-3*m/4:+8.2f} {rpar-3*m/16:+7.2f} {rtop-3*m/8:+5.2f} {len(flips):4}", flush=True)
            (Path(__file__).parent / f"twolevel-tape-{m}{'' if FROZEN == 4 else f'-f{FROZEN}'}.txt").write_text("".join(map(str, bits)) + "\n")


if __name__ == "__main__":
    main()
