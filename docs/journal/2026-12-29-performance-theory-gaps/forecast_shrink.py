"""How much of a forecast gain reaches the i9, by class of operation.

Every pair is (forecast wall ratio, measured wall ratio) against the same parent, for a full
decode of Wikidata on the i9. All come from results/calibration-record-2026-12-20.tsv in
research/cost-map. Left out: rows whose forecast is a kernel or stage ratio, and rows never
timed on the i9. `D` and `J` are the default and jcc32 builds.

Run: python3 forecast_shrink.py
"""

from math import log

RECOMBINED = [
    ("#3772 worker-kernel-stack D", 100.98 / 109.08, 1 - 0.0865),
    ("#3772 worker-kernel-stack J", 101.91 / 109.46, 1 - 0.0733),
    ("#3781 elim-v6b D", 0.9845, 0.9783),
    ("#3781 elim-v6b J", 0.9845, 0.9905),
    ("#3812 retained-ranks D", 98.552 / 102.42, 0.97594),
    ("#3812 retained-ranks J", 98.646 / 102.78, 0.9607),
    ("v5 factorial RBSM D", 0.9450, 0.9592),
    ("v5 factorial RBSM J", 0.9320, 0.9542),
    ("S* confirmation D", 0.9592, 0.95421),
    ("S* confirmation J", 0.9542, 0.96267),
    ("#3825 spell-long-fresh D", 0.985, 0.9933),
]
NEW = [
    ("#3800 split-flatq D", 95.79 / 101.13, 0.9881),
    ("#3800 split-flatq J", 96.79 / 102.13, 0.9816),
    ("#3786 retained-ranks-first D", 0.9629, 0.9629),
    ("#3786 retained-ranks-first J", 0.9687, 0.9556),
    ("#3791 width-queues D", 0.9922, 1.0029),
    ("#3791 width-queues J", 0.9868, 1.0000),
    ("#3814 settle-v6 D", 1 - 5.72 / 101.27, 0.9833),
    ("#3814 settle-v6 J", 1 - 5.88 / 101.54, 0.9888),
]
# Measured on 26 December, after that record: not used in either fit.
LATER = [
    ("H81 strip constructor", 0.979, 0.993),
    ("H81 strip constructor", 0.978, 0.990),
    ("b2v9 strip constructor", 0.977, 0.990),
    ("b2v9 strip constructor", 0.977, 0.995),
    ("LB64 over b2v9", 0.990, 1.042),
    ("LB64 over b2v9", 0.992, 1.040),
]


def fit(rows):
    """Least squares through the origin on log ratios: (slope, residual sd)."""
    slope = sum(log(p) * log(m) for _, p, m in rows) / sum(log(p) ** 2 for _, p, _ in rows)
    sd = (sum((log(m) - slope * log(p)) ** 2 for _, p, m in rows) / len(rows)) ** 0.5
    return slope, sd


for name, rows in (("recombined", RECOMBINED), ("new", NEW)):
    slope, sd = fit(rows)
    ideas = sorted({label.rsplit(" ", 1)[0] for label, _, _ in rows})
    print(f"{name}: {len(rows)} rows, {len(ideas)} ideas, slope {slope:.2f}, residual sd {sd:.4f}")
    for idea in ideas:
        left = [r for r in rows if r[0].rsplit(" ", 1)[0] != idea]
        print(f"  without {idea}: {fit(left)[0]:.2f}")

slope, _ = fit(NEW)
print(f"\nlater results, forecast shrunk by the `new` slope ({slope:.2f}):")
for label, p, m in LATER:
    print(f"  {label}: forecast {p:.3f}, shrunk {p**slope:.3f}, measured {m:.3f}")
print(f"\na 3% gain at the `new` slope needs a paper forecast of {1 - 0.97 ** (1 / slope):.1%}")
