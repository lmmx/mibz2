"""Cap headroom of the dense-block LIMIT-24 rule (r/max_len in [0.10, 0.14)): per block (cap - m24)/cap, and the
linear predictability of m24/n from r/max_len (could a pre-front predictor avoid refusals?)."""
import json
import numpy as np
for path, label in [("out/replay-x1-train.jsonl", "x1 TRAIN"), ("out/replay-distinct-dev.jsonl", "distinct DEV")]:
    rows = [json.loads(l) for l in open(path)]
    d = np.array([r["r"] / 900_000 for r in rows]); dense = d >= 0.10
    m16 = np.array([r["L16"]["m"] for r in rows]); m24 = np.array([r["L24"]["m"] for r in rows])
    cap = np.array([r["cap_m"] if r["cap_m"] is not None else 1 << 30 for r in rows], float)
    n = np.array([r["n"] for r in rows], float)
    sel = dense & (d < 0.14)
    h24 = (cap - m24) / cap; h16 = (cap - m16) / cap
    print(f"{label}: dense blocks {dense.sum()}, rule-L24 blocks {sel.sum()}; headroom at L24 min {h24[sel].min():.4f}, "
          f"blocks with headroom < 1% {(h24[sel] < 0.01).sum()}, < 2% {(h24[sel] < 0.02).sum()}; shipped L16 headroom on dense min {h16[dense].min():.4f}")
    if dense.sum() > 3:
        A = np.vstack([d[dense], np.ones(dense.sum())]).T
        coef, res, *_ = np.linalg.lstsq(A, m24[dense] / n[dense], rcond=None)
        pred = A @ coef; err = m24[dense] / n[dense] - pred
        print(f"   m24/n = {coef[0]:.3f} r/max_len + {coef[1]:.4f}; residual sd {err.std():.4f} (m/n units), max |err| {abs(err).max():.4f}")
        for r, dd, hh in sorted(zip([r['id'] for r in rows], d, h24), key=lambda t: t[1]):
            pass
    print("   r/max_len vs L24 headroom (dense, sorted):", [(round(float(a), 3), round(float(b), 3)) for a, b in sorted(zip(d[dense], h24[dense]))][-14:])
