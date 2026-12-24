"""summary of out/walk_R.jsonl: frame-R cost of the frame-R-optimal parses WITH their own source-row walks (parse-specific)."""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
X1n, X1r = 209_697_662, 15_141_602
IDX, TABLE, SCREEN = 1.33, X1r * 0.86 / 1e6, 0.736
rows = [json.loads(l) for l in open(os.path.join(HERE, "out", "walk_R.jsonl"))]
r8, n8 = sum(d["r"] for d in rows), sum(d["n"] for d in rows)
print(f"{len(rows)} blocks {[d['id'] for d in rows]}; x1 scale by r {X1r / r8:.3f}; table {TABLE:.2f} (analog)")
print("| parse (dp_full R model) | p | crossings | W_2 (x n) | stepped | copies | total, walks at p | total, walks at screen 0.736 (STOP) | vs 72.0 / 133.7 |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---|")
for k, p in (("RL", 2.85), ("L3", 4.45)):
    t = {kk: sum(d[k][kk] for d in rows) for kk in ("copies", "stepped", "cross_actual", "walk_2sided")}
    cr = t["cross_actual"] - t["stepped"]
    base = cr * p + (t["stepped"] + t["copies"]) * (p + IDX)
    a = (base + t["walk_2sided"] * p) * X1r / r8 / 1e6 + TABLE
    b = (base + t["walk_2sided"] * SCREEN) * X1r / r8 / 1e6 + TABLE
    print(f"| R_{k} | {p} | {cr:,} | {t['walk_2sided']:,} ({t['walk_2sided'] / n8:.4f}) | {t['stepped']:,} | {t['copies']:,} | {a:.1f} | {b:.1f} | "
          f"{'over' if a > 72.0 else 'under'}/{'over' if a > 133.7 else 'under'} ; screen {'over' if b > 72.0 else 'under'}/{'over' if b > 133.7 else 'under'} |")
