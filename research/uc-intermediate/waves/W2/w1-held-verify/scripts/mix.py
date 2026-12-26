"""Is the x1 HELD shift in forward events/r (and ':' fragments/r) a block-mix effect? Fit per-block count/n = a*(r/n)+b
on TRAIN, predict HELD from HELD's own r/n, and compare; also pool HELD without blocks outside TRAIN's r/n range.
usage: python3 mix.py -> out/mix.txt"""
import json
import numpy as np

T = [json.loads(l) for l in open("out/indep-x1-train.jsonl")]
H = [json.loads(l) for l in open("out/indep-x1-held.jsonl")]
lines = []
rmax = max(d["r"] / d["n"] for d in T)
for t, k in [("comma", "fwd_events"), ("comma", "cells"), ("colon", "frag_distinct"), ("quote", "fwd_events"), ("comma", "p_self")]:
    def arr(R):
        n = np.array([d["n"] for d in R], float); r = np.array([d["r"] for d in R], float)
        return n, r, np.array([d[t][k] for d in R], float)
    n, r, c = arr(T)
    A = np.vstack([r / n, (r / n) ** 2, np.ones_like(n)]).T
    coef = np.linalg.lstsq(A, c / n, rcond=None)[0]
    nh, rh, ch = arr(H)
    pred = (np.vstack([rh / nh, (rh / nh) ** 2, np.ones_like(nh)]).T @ coef) * nh
    keep = rh / nh <= rmax
    lines.append(f"{t}.{k}/r: TRAIN {c.sum()/r.sum():.4f}; HELD {ch.sum()/rh.sum():.4f} ({ch.sum()/rh.sum()/(c.sum()/r.sum())-1:+.3f}); "
                 f"HELD predicted from TRAIN fit on HELD r/n {pred.sum()/rh.sum():.4f} (measured/predicted {ch.sum()/pred.sum()-1:+.3f}); "
                 f"HELD without {int((~keep).sum())} block(s) above TRAIN max r/n {rmax:.3f}: {ch[keep].sum()/rh[keep].sum():.4f} "
                 f"({ch[keep].sum()/rh[keep].sum()/(c.sum()/r.sum())-1:+.3f})")
txt = "\n".join(lines); print(txt); open("out/mix.txt", "w").write(txt + "\n")
