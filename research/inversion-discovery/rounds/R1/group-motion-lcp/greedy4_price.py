"""Price greedy4.py output: exact-locatability V5-D (all kept) and the profit-filtered upper bound.

  python3 greedy4_price.py FILE.jsonl
The all-kept line is greedy3_price.py's model; ub_* lines are the free-parse optimum upper bound (greedy4.py
docstring), minus the band bitmap 827,858 x 0.67 ns. Bars 8.05 pf / 10.58 direct (holes.json).
"""
import json
import sys

rows = [json.loads(s) for s in open(sys.argv[1])]
m = sum(r["m"] for r in rows)
n = sum(r["n"] for r in rows)
full = len(rows) == 233
sv = 1.0 if full else 26_567_581 / m
BITMAP_MS = 827_858 * 0.67 / 1e6
BAR = {"pf": 8.05, "direct": 10.58, "pf_opt": 8.05, "direct_opt": 10.58}
print(f"blocks {len(rows)} (x1 {'exact' if full else 'projected by m'})")
for L0 in [int(k[1:]) for k in rows[0] if k.startswith("L") and k[1:].isdigit()]:
    for mode in ("pf", "direct", "pf_opt", "direct_opt"):
        ub = sum(r[f"L{L0}"]["ub_" + mode] for r in rows) * sv / 1e6 - BITMAP_MS
        nn = sum(r[f"L{L0}"]["ubn_" + mode] for r in rows)
        ng = sum(r[f"L{L0}"]["ubg_" + mode] for r in rows)
        print(f">= {L0:3d} B {mode:10s}: profit-filtered upper bound {ub:+6.2f} ms x1 (groups {ng:,}, members {nn:,}); "
              f"bar {BAR[mode]}; margin {ub - BAR[mode]:+.2f}; parse allowance per group {(ub - BAR[mode]) * 1e6 / max(1, ng * sv):+.1f} ns")
