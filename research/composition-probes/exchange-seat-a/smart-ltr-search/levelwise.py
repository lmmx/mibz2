"""Level-by-level adversarial climb for Smart LTR (answers 2026-12-11-1530-seat-a-top-level-overshoot#1).

Start from the best raw 64-pair tape found by a whole-tape climb from raw 1110 / 1100.
Then repeatedly double m: the new tape keeps the previous tape as its first half
(pairs [0, m/2), now interior apart from site 0) and climbs only on the new top level
[m/2, m), with a search budget proportional to the level size (STEPS_PER_SITE per site).
The new half starts as repeated 1110 / 1100. Moves: one- or two-bit flips and aligned
four-site block rewrites inside the top level; accept non-decreasing total cost.

Reported per level: total Q - 3m/4, the top level's own excess Q_top - 3L/4 (queries
with pair index in [m/2, m), b queries mapped to their pair), and the same for the
single-cycle repair of the whole tape. If the top-level excess roughly doubles with L,
Smart LTR's leading constant exceeds 3/8; if it stays bounded, the overshoot is o(L).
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


def split(bits):
    m = len(bits)
    _, log = READ(bits, trace=True)
    top = sum(1 for _, r, _, _ in log if (r if r < m else r - m) >= m // 2)
    return len(log), top


def climb(args):
    base, seed, steps = args
    rng = Random(seed)
    h = len(base)
    m = 2 * h
    tail = [int("11101100"[i % 8]) for i in range(h)]
    bits = list(base) + tail
    bits[-1] = 1
    q = split(bits)[0]
    for _ in range(steps):
        old = bits[:]
        mv = rng.random()
        if mv < 0.4:
            j = rng.randrange(h, m - 1); bits[j] ^= 1
        elif mv < 0.7:
            for j in rng.sample(range(h, m - 1), 2): bits[j] ^= 1
        else:
            k = h + 4 * rng.randrange(h // 4)
            w = rng.randrange(16)
            for i in range(4):
                if k + i < m - 1: bits[k + i] = (w >> i) & 1
        q2 = split(bits)[0]
        if q2 >= q:
            q = q2
        else:
            bits = old
    return q, bits


def report(bits, label):
    m = len(bits)
    q, top = split(bits)
    fixed, flips = JOIN(bits)
    rq, rtop = split(fixed)
    print(f"{label:>6} m={m:5}  Q-3m/4 {q-3*m/4:+6.2f}  top-level {top-3*(m//2)/4:+6.2f}"
          f"  | repaired: Q-3m/4 {rq-3*m/4:+6.2f}  top {rtop-3*(m//2)/4:+6.2f}  joins {len(flips)}", flush=True)


def main():
    seed_tape = (Path(__file__).parent / "seeded-deep.txt").read_text().split("best raw tape: ")[1].split()[0]
    bits = [int(c) for c in seed_tape]
    assert len(bits) == 64
    print(f"steps per top-level site: {STEPS_PER_SITE}; {SEEDS} seeds per level; best kept")
    report(bits, "start")
    with Pool() as pool:
        while len(bits) < 2048:
            h = len(bits)
            res = pool.map(climb, [(bits, 7919 * h + s, STEPS_PER_SITE * h) for s in range(SEEDS)])
            bits = max(res, key=lambda r: r[0])[1]
            report(bits, "level")
    (Path(__file__).parent / "levelwise-tape.txt").write_text("".join(map(str, bits)) + "\n")


if __name__ == "__main__":
    main()
