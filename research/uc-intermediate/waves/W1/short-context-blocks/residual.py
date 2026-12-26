"""The held-out (distinct) per-byte penalty that the count model does not explain, and what it does to Body A if it
scales with retained rows. Measured: 0.5.35 fresh first call on wikidata-distinct, x1.652-1.672 the x4 call a byte
(wall), user CPU x1.78-1.82 a byte (model/inputs/pic-vocab_prices.md 'Held-out call', bundle 4cc6dcbb, E3).
Model ratio: penalty.py (0.5.38 stage prices) plus the 0.5.35 variant with MTF + Pass 1 = 67.0 ms x1 for the front."""
import json
from price import X1_N
ML = 900_000
x1_b, d_b = 1.450, 2.099                      # ns/B, out/penalty.txt (0.5.38 prices)
front_x1 = 0.201; front_d = 0.362
x1_35 = x1_b + front_x1 * (67.0 / 42.0 - 1); d_35 = d_b + front_d * (67.0 / 42.0 - 1)
print(f"model per-byte ratio distinct/x1: 0.5.38 prices {d_b/x1_b:.3f}, 0.5.35 prices {d_35/x1_35:.3f}")
rows = [json.loads(l) for l in open("out/replay-distinct-dev.jsonl")]
m_mean = sum(r["L16"]["m"] for r in rows) / len(rows); r_mean = sum(r["r"] for r in rows) / len(rows)
n_mean = sum(r["n"] for r in rows) / len(rows)
for meas in (1.78, 1.80, 1.82):
    resid = meas * x1_35 - d_35
    print(f"measured CPU ratio {meas}: unexplained {resid:.3f} ns/B = {resid*n_mean/1e3:.0f} us a block = {resid*n_mean/m_mean:.2f} ns per retained row "
          f"(or {resid*n_mean/r_mean:.2f} ns per run); model explains {(d_35/x1_35-1)/(meas-1):.0%} of the excess")
# Body A sensitivity: if the residual scales with retained rows, an added retained row in the distinct regime costs
# 2.17 + resid_per_row; Body A adds rows on its L24 blocks.
RULE = lambda d: 16 if d < 0.1 else (24 if d < 0.14 else 16)
for path, label in [("out/replay-distinct-dev.jsonl", "distinct DEV"), ("out/replay-x1-train.jsonl", "x1 TRAIN")]:
    rr = [json.loads(l) for l in open(path)]
    sc = X1_N / sum(r["n"] for r in rr)
    dm = sum(r[f"L{RULE(r['r']/ML)}"]["m"] - r["L16"]["m"] for r in rr)
    for per_row in (1.0, 2.27):
        print(f"{label}: Body A adds {dm} retained rows; at +{per_row} ns a row of unmodelled residency: {-dm*per_row*sc/1e6:+.2f} x1 ms")
