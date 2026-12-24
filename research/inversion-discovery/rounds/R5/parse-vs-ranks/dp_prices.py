"""R5 parse-vs-ranks: exact all-parse lower bound of the frame-L cost model at each select price.

usage: python3 dp_prices.py ID [ID ...] >> out/dp_prices.jsonl

For select price p (ns) the per-block minimum over ALL parses (boundaries, sides, sources, steps) of
    p x (sum of per-position minimal crossing costs c_sigma(q) on copied positions + stepped positions)
    + (hop 1.433 + le64 1.02) x copies
is the c-DP with lambda = 2.453 / p (pvr.dp_parse). Bytes (0.017/B) and the fused settle are added in pricing.
ANALYSIS ORACLES only (sa, lcp, isa).
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/parse-vs-ranks")
import pvr  # noqa: E402

B = pvr.B
PRICES = dict(L1=0.67, L2=1.33, RL=2.85, L3=4.45)
BODY = 1.433 + 1.02


def run(bid):
    b = B.load(bid)
    n = b.n
    isa = b.isa()
    st, ln, _ = b.runs()
    r = len(st)
    runid = np.repeat(np.arange(r), ln)
    Lp, Ls, Sp, Ss = pvr.one_sided(b.sa, b.lcp)
    Rp = (np.arange(n) + Lp).tolist()
    Rs = (np.arange(n) + Ls).tolist()
    cB = np.ones(n + 1, np.int64)
    cA = np.ones(n + 1, np.int64)
    qq = np.arange(1, n)
    okb = Lp[qq - 1] >= 1
    cB[qq[okb]] = (runid[isa[qq[okb]]] != runid[isa[Sp[qq - 1][okb] + 1]]).astype(np.int64)
    oka = Ls[qq - 1] >= 1
    cA[qq[oka]] = (runid[isa[qq[oka]]] != runid[isa[Ss[qq - 1][oka] + 1]]).astype(np.int64)
    cB[0] = cA[0] = cB[n] = cA[n] = 0
    out = dict(id=bid, n=int(n), r=int(r), z=None)
    cBl, cAl = cB.tolist(), cA.tolist()
    for k, p in PRICES.items():
        lam = BODY / p
        v, ph = pvr.dp_parse(cBl, cAl, Rp, Rs, n, lam)
        copies = sum(1 for (_, _, kd) in ph if kd > 0)
        out[k] = dict(p=p, lam=lam, value=v, copies=copies, ns=v * p)  # ns per block (without bytes / settle)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
