"""Per-byte view of the SPI(',') constructor counts and the block-regime dependence (independent census).
usage: python3 regime.py  -> out/regime.txt"""
import json
import numpy as np

sets = {lab: [json.loads(l) for l in open(f"out/indep-{lab}.jsonl")] for lab in ("x1-train", "x1-held", "distinct-dev", "distinct-held")}
lines = []
for lab, R in sets.items():
    n = np.array([d["n"] for d in R], float); r = np.array([d["r"] for d in R], float); m = np.array([d["m"] for d in R], float)
    c = np.array([d["comma"]["cells"] for d in R], float); f = np.array([d["comma"]["fwd_events"] for d in R], float)
    V = np.array([d["comma"]["V"] for d in R], float); P = np.array([d["comma"]["p_self"] for d in R], float)
    lam = np.array([d["comma"]["Lam"] for d in R], float)
    rn = r / n
    A = np.vstack([rn, np.ones_like(rn)]).T
    kc = np.linalg.lstsq(A, c / n, rcond=None)[0]; kf = np.linalg.lstsq(A, f / n, rcond=None)[0]
    lines.append(f"[{lab}] blocks {len(R)}: r/n mean {rn.mean():.4f} [min {rn.min():.4f}, max {rn.max():.4f}]; m/n {m.sum()/n.sum():.4f}; "
                 f"',' V/n {V.sum()/n.sum():.5f}, pieces/n {P.sum()/n.sum():.5f}, Lambda/n {lam.sum()/n.sum():.4f}")
    lines.append(f"      backward cells/n {c.sum()/n.sum():.4f} (= {kc[0]:.3f} r/n + {kc[1]:.4f}); forward events/n {f.sum()/n.sum():.4f} "
                 f"(= {kf[0]:.3f} r/n + {kf[1]:.4f}); blocks with r/n > 0.10: {(rn > 0.10).sum()}")
    hi = np.argsort(-rn)[:3]
    lines.append("      densest blocks: " + "; ".join(f"id {R[i]['id']} r/n {rn[i]:.3f} cells/r {c[i]/r[i]:.3f} fwd/r {f[i]/r[i]:.3f} cells/n {c[i]/n[i]:.3f}" for i in hi))
txt = "\n".join(lines)
print(txt)
open("out/regime.txt", "w").write(txt + "\n")
