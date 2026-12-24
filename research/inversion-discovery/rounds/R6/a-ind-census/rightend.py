"""R6 a-ind-census: right-end Rauzy induction on the r-run exchange, fixation of (pi_H, d) in Rauzy steps
and in Zorich steps (a Zorich step = a maximal batch of consecutive steps with the same type and winner;
an equal-length step closes its batch). Uses geo.py ('right' = rightmost coincidence each step).
usage: python3 rightend.py id [id ...]   -> one JSON line per block"""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R6/a-ind-census')
import geo as G

log = []
orig = G.Geo.step
def step(self, c):
    out = orig(self, c)
    log.append((out[1], out[2]))
    return out
G.Geo.step = step

for a in sys.argv[1:]:
    i = int(a)
    blk = G.B.load(i)
    n = blk.n
    st, ln, by = blk.runs()
    r = len(st)
    H = np.zeros(n, bool); H[st] = True
    rem = np.full(n, G.BIG, np.int64)
    log.clear()
    g, res = G.run_policy(blk, 'right', ~H, rem)
    kinds = np.array([k for k, w in log]); wins = np.array([w for k, w in log])
    newb = np.ones(len(log), bool)
    newb[1:] = (kinds[1:] == 2) | (kinds[1:] != kinds[:-1]) | (wins[1:] != wins[:-1])
    newb[1:] |= (kinds[:-1] == 2)
    bat = np.cumsum(newb)                       # Zorich index after step k (1-based steps -> bat[k-1])
    fix, d = G.fixation(blk, H, rem, g.steps)
    m2 = d >= 2
    zfix = np.where(fix > 0, bat[np.maximum(fix, 1) - 1], 0)
    out = dict(block=i, r=r, rauzy_steps=g.steps, zorich_steps=int(bat[-1]),
               all_fixed_rauzy_over_r=round(float(fix.max()) / r, 4), all_fixed_zorich_over_r=round(float(zfix.max()) / r, 4))
    for f in (0.488, 0.70, 0.827, 1.0):
        out[f'zorich@{f}r'] = [round(float((zfix <= f * r).mean()), 4), round(float((zfix[m2] <= f * r).mean()), 4)]
    out['zorich_q50_90_99_over_r_d2'] = [round(float(x) / r, 4) for x in np.quantile(zfix[m2], [0.5, 0.9, 0.99])]
    print(json.dumps(out), flush=True)
