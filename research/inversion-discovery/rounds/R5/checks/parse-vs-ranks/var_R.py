"""Check of parse-vs-ranks frame-R RL exclusion: re-run the exact DP LB with weaker but still-necessary charges.
V0 = author model (2/crossing, step = p+IDX, copy = search+IDX).
V1 = no IDX insert on stepped rows (step = p).
V2 = V1 and no insert per copy (copy = 1 search access).
V3 = V2 and 1 access per crossing (source row streamed from the time-ordered row array).
V4 = V3 + one mispredict 3.65 (i9p:5146) per copy. V5 = V1 + mispredict per copy. V6 = V3 + 25 ns per copy (P10 per-band handling analog, low end).
usage: python3 var_R.py ID ... ; ANALYSIS ORACLES only."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/parse-vs-ranks")
import pvr
B = pvr.B
p, IDX = 2.85, 1.33
def run(bid):
    b = B.load(bid); n = b.n; isa = b.isa(); st, ln, _ = b.runs(); r = len(st)
    runid = np.repeat(np.arange(r), ln)
    Lp, Ls, Sp, Ss = pvr.one_sided(b.sa, b.lcp)
    Rp = (np.arange(n) + Lp).tolist(); Rs = (np.arange(n) + Ls).tolist()
    cB = np.ones(n + 1, np.int64); cA = np.ones(n + 1, np.int64)
    qq = np.arange(1, n)
    ok = Lp[qq - 1] >= 1
    cB[qq[ok]] = (runid[isa[qq[ok]]] != runid[isa[Sp[qq - 1][ok] + 1]])
    ok = Ls[qq - 1] >= 1
    cA[qq[ok]] = (runid[isa[qq[ok]]] != runid[isa[Ss[qq - 1][ok] + 1]])
    cB[0] = cA[0] = cB[n] = cA[n] = 0
    fv = int(np.minimum(cB, cA).sum())
    out = dict(id=bid, n=int(n), r=int(r), fv=fv, w1=int((ln == 1).sum()))
    for name, kc, step, lam in (("V0", 2, (p + IDX) / p, (p + IDX) / p), ("V1", 2, 1.0, (p + IDX) / p),
                                ("V2", 2, 1.0, 1.0), ("V3", 1, 1.0, 1.0), ("V4", 1, 1.0, (p + 3.65) / p), ("V5", 2, 1.0, (p + IDX + 3.65) / p),
                                ("V6", 1, 1.0, (p + 25.0) / p)):
        v, ph = pvr.dp_parse((kc * cB).tolist(), (kc * cA).tolist(), Rp, Rs, n, lam, step=step)
        out[name] = dict(ns_per_run=v * p / r, copies=sum(1 for x in ph if x[2] > 0), stepped=sum(1 for x in ph if x[2] == 0))
    return out
for a in sys.argv[1:]:
    print(json.dumps(run(int(a))), flush=True)
