"""R4 offset-rule-visits, part 1b: repair cost of the oracle-free (transferred-key) offset rules a0 / a1.
For every phrase start s missed by R'(K_pool) (K learned leave-one-out on the other listed blocks), the copy
decoder must reach isa[s] by psi steps from the last retained text position <= s: gap(s) = s - prev(s).
Reports missed starts and sum of gaps (each a rank-op / interval-walk step). sa/isa = analysis oracles.
usage: python3 defs2.py ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import common as C  # noqa: E402
import lz  # noqa: E402
from defs import keys  # noqa: E402

B = C.B


def main(ids):
    per = {}
    for i in ids:
        b = B.load(i)
        out, _ = lz.parse(b)
        isa = b.isa()
        sA = out["A"][0].astype(np.int64)
        K0, K1, _ = keys(b)
        per[i] = dict(K0=K0, K1=K1, sA=sA, SA=isa[sA], sa=b.sa.astype(np.int64), p=b.p,
                      m=int(b.open_retained().sum()), n=b.n)
    for i in ids:
        d = per[i]
        rec = dict(id=i, n=d["n"], m=d["m"], zA=len(d["sA"]), sa_p=int(d["sa"][d["p"]]))
        for name in ("a0", "a1"):
            pool = np.unique(np.concatenate([per[j][f"K{name[1]}"][per[j]["SA"]] for j in ids if j != i]))
            hit = np.isin(d[f"K{name[1]}"], pool)
            hit[d["p"]] = True
            P = np.sort(d["sa"][np.flatnonzero(hit)])
            miss = ~hit[d["SA"]]
            s = d["sA"][miss]
            prev = P[np.searchsorted(P, s, side="right") - 1]
            g = s - prev
            rec[f"{name}_X"] = int(hit.sum())
            rec[f"{name}_missed"] = int(miss.sum())
            rec[f"{name}_gap_sum"] = int(g.sum())
            rec[f"{name}_gap_mean"] = round(float(g.mean()), 2) if len(g) else 0.0
        print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]])
