"""R5 parse-vs-ranks: source-row walks for the frame-R optimal parses of dp_full.py (parse-specific, not all-parse).

usage: python3 walk_R.py ID [ID ...] >> out/walk_R.jsonl

For the exact frame-R DP parse at RL 2.85 and L3 4.45 (dp_full.py cost model), evaluate with pvr.evaluate:
actual crossings with the nearest source (cross_actual, steps included), forward walk union W_f and the
two-sided min cover W_2 from held positions (phrase starts and stepped positions) to every crossing source.
ANALYSIS ORACLES only.
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/parse-vs-ranks")
import pvr  # noqa: E402

B = pvr.B
IDX = 1.33
PRICES = dict(RL=2.85, L3=4.45)


def run(bid):
    b = B.load(bid)
    n = b.n
    isa = b.isa()
    st, ln, _ = b.runs()
    r = len(st)
    head = np.zeros(n, bool)
    head[st] = True
    tail = np.zeros(n, bool)
    tail[st + ln - 1] = True
    runid = np.repeat(np.arange(r), ln)
    fH = np.zeros(n + 1, np.int64)
    fT = np.zeros(n + 1, np.int64)
    fH[1:n] = head[isa][1:]
    fT[1:n] = tail[isa][1:]
    Bf = fH & fT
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
        lam = (p + IDX) / p
        v, ph = pvr.dp_parse(cB2, cA2, Rp, Rs, n, lam, step=lam)
        e = pvr.evaluate(f"R_{k}", ph, n, fH.tolist(), fT.tolist(), Bf.tolist(), Lp, Ls, Sp, Ss, isa, runid, head, tail)
        out[k] = {kk: e[kk] for kk in ("copies", "stepped", "copied", "cross_actual", "walk_union", "walk_2sided", "lawX")}
        out[k]["value"] = v
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
