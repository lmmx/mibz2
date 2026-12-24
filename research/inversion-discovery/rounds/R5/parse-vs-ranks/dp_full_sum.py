"""summary of out/dp_full.jsonl (first 8 = primary sample, all 16 = with extension), x1 ms r-scaled."""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
X1n, X1r = 209_697_662, 15_141_602
BYTES, CRC, SETTLE = X1n * 0.017 / 1e6, 10.09, 14.50          # prices.md s0 output floors
CAP_L, ALLOW_R10, ALLOW_RBE = 28.92, 72.0, 133.7              # prices.md s3 cap; oracle-price-list check allowances
TABLE = X1r * 0.86 / 1e6                                     # pass1_thin_run analog i9p:5167-5174 (labelled)
rows_all = [json.loads(l) for l in open(os.path.join(HERE, "out", "dp_full.jsonl"))]
for label, rows in (("primary 8", rows_all[:8]), ("all 16", rows_all)):
    r = sum(d["r"] for d in rows)
    print(f"## {label}: {[d['id'] for d in rows]}  r {r:,}, scale x1/r {X1r / r:.3f}")
    print("| price | frame L exact LB: selects 2/crossing + steps + copy body + (S,Len) | + bytes 3.56 + CRC floor 10.09 | + bytes + fused settle 14.50 | vs cap 28.92 | crossings/r | steps/r | copies/r |")
    print("|---|---:|---:|---:|---|---:|---:|---:|")
    for k in ("L1", "L2", "RL", "L3"):
        e = [d[f"L_{k}"] for d in rows]
        ms = sum(x["ns"] for x in e) * X1r / r / 1e6
        a, b2 = ms + BYTES + CRC, ms + BYTES + SETTLE
        print(f"| {k} {e[0]['p']} | {ms:.2f} | {a:.2f} | {b2:.2f} | {'EXCLUDED' if a > CAP_L else 'under'} ({a - CAP_L:+.2f} / {b2 - CAP_L:+.2f}) | "
              f"{sum(x['crossings'] for x in e) / r:.4f} | {sum(x['stepped'] for x in e) / r:.4f} | {sum(x['copies'] for x in e) / r:.4f} |")
    print("| price | frame R exact LB: 2/crossing + (step + insert) + (search + insert)/copy | + table 13.02 (analog) | ns/run | vs 72.0 (10 GB/s, 4.76 ns/run) | vs 133.7 (break-even, 8.83 ns/run) | crossings/r | steps/r | copies/r |")
    print("|---|---:|---:|---:|---|---|---:|---:|---:|")
    for k in ("L1", "L2", "RL", "L3"):
        e = [d[f"R_{k}"] for d in rows]
        ms = sum(x["ns"] for x in e) * X1r / r / 1e6
        t = ms + TABLE
        print(f"| {k} {e[0]['p']} | {ms:.2f} | {t:.2f} | {t * 1e6 / X1r:.2f} | {'EXCLUDED' if t > ALLOW_R10 else 'under'} ({t - ALLOW_R10:+.1f}) | "
              f"{'EXCLUDED' if t > ALLOW_RBE else 'under'} ({t - ALLOW_RBE:+.1f}) | {sum(x['crossings'] for x in e) / r:.4f} | "
              f"{sum(x['stepped'] for x in e) / r:.4f} | {sum(x['copies'] for x in e) / r:.4f} |")
    # per-block spread at the decisive prices
    print("per-block frame L at L2 (ns/run, incl. bytes 0.2354 + CRC 0.6664 per run; cap 1.910): " + ", ".join(
        f"{d['id']}:{d['L_L2']['ns'] / d['r'] + (BYTES + CRC) * 1e6 / X1r:.3f}" for d in rows))
    print("per-block frame L at L1 (ns/run, same floors): " + ", ".join(
        f"{d['id']}:{d['L_L1']['ns'] / d['r'] + (BYTES + CRC) * 1e6 / X1r:.3f}" for d in rows))
    print("per-block frame R at RL 2.85 (ns/run incl. table 0.86): " + ", ".join(
        f"{d['id']}:{d['R_RL']['ns'] / d['r'] + 0.86:.2f}" for d in rows))
    print("per-block frame R at L3 4.45 (ns/run incl. table 0.86): " + ", ".join(
        f"{d['id']}:{d['R_L3']['ns'] / d['r'] + 0.86:.2f}" for d in rows))
    print()
