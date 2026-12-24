"""a0/a1 with LARGER oracle-free key pools (the inventor's scope gap: 'keys learned from all 116 held-out
blocks'): for each target block, pools of the other 7 fresh blocks, then + 8, 16, 24, 32 more blocks (key files
from keydump.py, never the target's own).  Coverage of the target's S_A, |R'|/m (R' = rows whose key is in the
pool, plus p), and repair psi-steps for the misses (defs2.py rule).  usage: python3 poolcov.py TARGET_IDS"""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import common as C
import lz
from defs import keys
KD = "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits/keys/"
V16 = np.dtype((np.void, 16))
FRESH = [63, 128, 190, 248, 321, 386, 3, 403]
MORE = [5, 30, 61, 95, 132, 170, 200, 214, 221, 252, 282, 311, 344, 377, 409, 425,
        12, 45, 77, 116, 157, 196, 266, 299, 333, 357, 383, 395, 7, 22, 40, 89]
def load_keys(i, name):
    a = np.load(KD + f"k_{i}.npz")[name]
    return np.ascontiguousarray(a).view(V16).ravel()
for t in map(int, sys.argv[1:]):
    b = C.B.load(t)
    out, _ = lz.parse(b)
    isa = b.isa()
    sA = out["A"][0].astype(np.int64)
    SA = isa[sA]
    K0, K1, _ = keys(b)
    m = int(b.open_retained().sum())
    sa = b.sa.astype(np.int64)
    order = [j for j in FRESH if j != t] + MORE
    rec = dict(id=t, m=m, zA=len(sA))
    for name, K in (("a0", K0), ("a1", K1)):
        res = []
        for P in (7, 15, 23, 31, 39):
            pool = np.unique(np.concatenate([load_keys(j, "K" + name[1]) for j in order[:P]]))
            hit = np.isin(K, pool)
            hit[b.p] = True
            cov = float(hit[SA].mean())
            Ps = np.sort(sa[np.flatnonzero(hit)])
            miss = ~hit[SA]
            s = sA[miss]
            prev = Ps[np.searchsorted(Ps, s, side="right") - 1]
            res.append(dict(pool=P, cov=round(cov, 4), X_per_m=round(int(hit.sum()) / m, 4),
                            missed=int(miss.sum()), steps_per_m=round(float((s - prev).sum()) / m, 3)))
        rec[name] = res
    print(json.dumps(rec), flush=True)
