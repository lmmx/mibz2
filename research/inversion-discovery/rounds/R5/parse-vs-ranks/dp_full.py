"""R5 parse-vs-ranks: exact all-parse lower bounds with the minimal NECESSARY accesses per event.

usage: python3 dp_full.py ID [ID ...] >> out/dp_full.jsonl

Per position q the minimal crossing indicator c_sigma(q) (first-visit law; pvr.analyse) is charged
  2 accesses per crossing: the source row x_{s+d} (stored-row read or >= 1 walk step) + the select,
  1 access per stepped position (psi step), and per copy:
  frame L ('L'):  hop 1.433 + le64 1.02 (copy body) + 1 access for the minimal (S, Len)
  frame R ('R'):  1 source-search access + 1 row-space index insert IDX (held row), and each stepped row
                  also inserted (IDX); reach = nearest-earlier lcp (optimistic: an index of held rows only
                  reaches less; an index of all positions costs n inserts).
All accesses at one price p per regime; IDX = 1.33 (i9p:4961) in every regime (favourable).
DP = pvr.dp_parse with per-position side costs 2 c_sigma, step cost and lambda in units of p.
ANALYSIS ORACLES only (sa, lcp, isa).
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/parse-vs-ranks")
import pvr  # noqa: E402

B = pvr.B
PRICES = dict(L1=0.67, L2=1.33, RL=2.85, L3=4.45)
BODY, IDX = 1.433 + 1.02, 1.33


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
    cB2, cA2 = (2 * cB).tolist(), (2 * cA).tolist()
    out = dict(id=bid, n=int(n), r=int(r))
    for k, p in PRICES.items():
        for frame, step, lam in (("L", 1.0, (BODY + p) / p), ("R", (p + IDX) / p, (p + IDX) / p)):
            v, ph = pvr.dp_parse(cB2, cA2, Rp, Rs, n, lam, step=step)
            copies = sum(1 for (_, _, kd) in ph if kd > 0)
            stepped = sum(1 for (_, _, kd) in ph if kd == 0)
            cross = round(v - lam * copies - step * stepped) // 2
            out[f"{frame}_{k}"] = dict(p=p, lam=lam, step=step, value=v, copies=copies, stepped=stepped,
                                       crossings=cross, ns=v * p)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
