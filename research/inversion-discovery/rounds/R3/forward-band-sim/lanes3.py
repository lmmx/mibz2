"""Lane order heuristics: tasks (non-literal segments) in row order vs tallest-first (segment height is known
from the segment walk before any simulation) vs oracle longest-first (LPT, needs the work: not implementable).
Round model as lanes2.py (cost of a round with b busy lanes = max(Lat, b*c)).  usage: python3 lanes3.py C LAT ID..."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import lanes2 as L2
c, lat = float(sys.argv[1]), float(sys.argv[2]); L2.C_TP = c
num = {"row": 0.0, "tall": 0.0, "lpt": 0.0}; den = 0; corr = []
for a in sys.argv[3:]:
    bt = L2.band_table(B.load(int(a)))
    sid = bt["sid"]; us, inv = np.unique(sid, return_inverse=True)
    work = np.bincount(inv, weights=bt["ss"]).astype(np.int64)
    height = np.bincount(inv, weights=bt["h"]).astype(np.int64)
    corr.append(float(np.corrcoef(work, height)[0, 1]))
    for tag, order in (("row", np.arange(len(work))), ("tall", np.argsort(-height, kind="stable")), ("lpt", np.argsort(-work, kind="stable"))):
        cost, mk = L2.rounds_cost(work[order], 8, lat); num[tag] += cost
    den += int(work.sum())
print(json.dumps(dict(c=c, lat=lat, blocks=[int(x) for x in sys.argv[3:]], corr_work_height_mean=round(float(np.mean(corr)), 3),
                      **{f"{k}_ns_per_ss": round(v / den, 3) for k, v in num.items()},
                      **{f"{k}_penalty_pct": round(100 * (v / den / c - 1), 1) for k, v in num.items()})))
