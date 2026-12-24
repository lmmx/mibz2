"""Skip-wiring census (literal-streaks R1): every retained row x whose successor y = psi_R(x) is 'skippable'
gets a jump link J(x) = psi_R^(1+s)(x) over s <= K-1 consecutive skippable rows (composite word <= 16 B, an
inline code). The tour is the J-orbit from p; the dead (never visited) rows are implicit (alternation emerges
from the walk; no eliminated set is decided locally, cf. oracleAltElim_not_local_LF).
skippable(y): y in a maximal L-run of width W0..16, y != p, y not one of the 96 lane anchors.
Simulated on the oracle tour (sa); counts the per-run (w >= W0) and per-row work the wiring would do.
usage: skipwire.py W0 K IDS
"""
import sys, json, collections
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
W0 = int(sys.argv[1]); K = int(sys.argv[2]); arg = sys.argv[3]
ids = B.ids() if arg == "all" else (B.split()[0] if arg == "fit" else (B.split()[1] if arg == "held" else [int(x) for x in arg.split(",")]))
LIMIT = 16

def sim(b):
    n, p = b.n, b.p
    st, ln, by = b.runs()
    mask = b.open_retained()
    R = np.flatnonzero(mask); m = len(R)
    rows, t, lens = b.tour(mask)           # rows in tour order, z_0 = p (t=0)
    assert rows[0] == p
    wrow = np.repeat(ln, ln)               # maximal run width of each row
    D = np.full(n, -1, np.int64); D[R] = np.arange(m)
    root = D[p]; anchors = set(((root + (np.arange(96) * m) // 96) % m).tolist())
    anc = np.zeros(n, bool); anc[R[np.array(sorted(anchors))]] = True
    skp = (wrow[rows] >= W0) & (wrow[rows] <= LIMIT) & (rows != p) & ~anc[rows]
    L = lens
    # greedy J-orbit
    visits = 0; i = 0; dead = 0; jumps = collections.Counter(); wl = []
    sk = skp.tolist(); Ll = L.tolist()
    while i < m:
        visits += 1
        s = 0; tot = Ll[i]
        while s < K - 1 and i + 1 + s < m and sk[i + 1 + s] and tot + Ll[i + 1 + s] <= 16:
            tot += Ll[i + 1 + s]; s += 1
        jumps[s] += 1; dead += s
        i += 1 + s
    # work the fused wiring does (independent of liveness): rows whose successor is skippable with a short
    # composite, and the w >= W0 thin runs those successors lie in (per-run lookups)
    succ_sk = np.zeros(m, bool); succ_sk[:-1] = skp[1:] & (L[:-1] + L[1:] <= 16)
    runid = np.repeat(np.arange(len(st)), ln)
    runs_touched = len(np.unique(runid[rows[1:][succ_sk[:-1]]]))
    lit = L == 1
    return dict(id=b.id, m=m, visits=visits, dead=dead, dead_frac=dead / m,
                jump_rows=int(succ_sk.sum()), runs_lookups=int(runs_touched),
                cand_runs=int(((ln >= W0) & (ln <= LIMIT)).sum()),
                literal_dead=0, jumps={int(k): int(v) for k, v in jumps.items()},
                rows_w_ge_W0=int(skp.sum()), literal_visits=int(lit.sum()))

tot = collections.Counter(); jt = collections.Counter()
for i in ids:
    o = sim(B.load(i)); print(json.dumps(o), flush=True)
    for k, v in o.items():
        if isinstance(v, int) and k != "id": tot[k] += v
    for k, v in o["jumps"].items(): jt[k] += v
tot = dict(tot); tot["jumps"] = dict(jt)
print("TOTAL", json.dumps(tot))
print("dead / m = %.4f ; visits / m = %.4f" % (tot["dead"] / tot["m"], tot["visits"] / tot["m"]))
