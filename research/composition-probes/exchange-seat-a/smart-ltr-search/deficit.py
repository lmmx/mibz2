"""Aggregate and chronological slack deficits for Smart LTR (Seat B's 08:18/08:25 accounting).

Summing Seat B's per-group slack s_g = phi(g)-phi(g+l)+2b_g-(4c-3l) >= 0 over the
interior groups telescopes to 4Q - 3M = 2B - sum(s_g) + O(1). So "aggregate
supply covers demand up to o(N)" is *equivalent* to Q <= 3N/8 + o(N); the
chronological prefix deficit is a stronger, merely sufficient, condition.
This script reports, per tape: Q - 3M/4, charges B, slack units S = sum(s_g)/2,
aggregate shortfall B - S, and the largest prefix deficit (charges at or before a
frontier minus slack units from strictly earlier groups).
"""
from pathlib import Path
from random import Random
from runpy import run_path
from itertools import groupby

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
SLACK = run_path(str(PROBES / "exchange-seat-b/parent-slack/check.py"))


def measure(bits):
    m = len(bits)
    counts, log = MODEL["read"](bits, trace=True)
    q = sum(counts.values())
    parents, slots = SLACK["supplies"](bits, log)
    # Telescoped identity check on the interior groups used by `supplies`.
    events = sorted([(2 * j - 1, 1) for j in parents] + [(g, 0) for g in slots])
    run = worst = 0
    # slot at g (strictly earlier) before a demand at the same f: demands sort after supplies at equal key,
    # but a slot at g == f is the demand's own group; exclude it by ordering demand first there.
    events = sorted([(2 * j - 1, 0) for j in parents] + [(g, 1) for g in slots])
    for _, kind in events:
        run += 1 if kind == 0 else -1
        worst = max(worst, run)
    return q - 3 * m / 4, len(parents), len(slots), len(parents) - len(slots), worst


def main():
    rng = Random(20261211)
    print("tape                         M        Q-3M/4   charges  slack-units  aggregate(B-S)  max-prefix-deficit")
    for order in (11, 13, 15, 17):
        n = 2 ** order
        for name, p, s in (("all-zero", "0", "0"), ("1110/1100", "1110", "1100"), ("1100/1110", "1100", "1110"),
                           ("10/0", "10", "0")):
            bits, _ = MODEL["pattern"](n, p, s)
            print(f"{name:12} repaired {n//2:10} " + "  ".join(f"{x:+10.1f}" if isinstance(x, float) else f"{x:10}" for x in measure(bits)))
        raw = [1] + [rng.randrange(2) for _ in range(n // 2 - 2)] + [1]
        bits, _ = MODEL["FAMILY"]["join_cycles"](raw)
        print(f"{'random':12} repaired {n//2:10} " + "  ".join(f"{x:+10.1f}" if isinstance(x, float) else f"{x:10}" for x in measure(bits)))


if __name__ == "__main__":
    main()
