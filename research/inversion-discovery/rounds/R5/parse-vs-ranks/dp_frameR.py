"""R5 parse-vs-ranks: exact all-parse lower bound for a rank-arithmetic ACQUISITION of a full parse (frame R).

usage: python3 dp_frameR.py ID [ID ...] >> out/dp_frameR.jsonl

Cost model per block at select price p (ns): p x (per-position minimal crossings c_sigma(q) on copied positions)
  + (p + IDX) x stepped  (a psi step, and the stepped row inserted into the row-space source index)
  + (p + IDX) x copies   (one source-search access, and the phrase-start row inserted into the index)
IDX = 1.33 (rand_hop_mlp_open_l2 scatter, i9p:4961). Reach = nearest-earlier lcp (optimistic for a held-row index),
source rows / crossing detection FREE, so the value is a lower bound for that regime. DP = pvr.dp_parse with
lambda = step = (p + IDX) / p. ANALYSIS ORACLES only.
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/parse-vs-ranks")
import pvr  # noqa: E402

B = pvr.B
PRICES = dict(L2=1.33, RL=2.85, L3=4.45)
IDX = 1.33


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
    out = dict(id=bid, n=int(n), r=int(r))
    cBl, cAl = cB.tolist(), cA.tolist()
    for k, p in PRICES.items():
        lam = (p + IDX) / p
        v, ph = pvr.dp_parse(cBl, cAl, Rp, Rs, n, lam, step=lam)
        copies = sum(1 for (_, _, kd) in ph if kd > 0)
        stepped = sum(1 for (_, _, kd) in ph if kd == 0)
        out[k] = dict(p=p, lam=lam, value=v, copies=copies, stepped=stepped, ns=v * p)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
