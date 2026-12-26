"""Q5: extra counts for pricing B1/B2f/B3 (x1 TRAIN, E0; oracle-derived, analysis only).
  coh_runs     maximal runs (text order) of visits in coherent bands (B1 branch-entry count)
  fan1_bands   bands with exactly one successor band (B2f per-band work)
  ll_cov64     share of B3-eligible pairs whose two bytes lie in the 64 most frequent literal bytes of TRAIN
               (capped arithmetic pair codes, 4,096 entries) and the J-walk visits with that cap
Usage: python3 q5.py ID [ID...]   (needs pi.json and s64.json from q5.py fit)
"""
import sys, json, os
import numpy as np
HERE = __file__.rsplit("/", 1)[0]
ROOT = HERE.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools"); sys.path.insert(0, ROOT + "/census"); sys.path.insert(0, HERE)
import blocks as B
import bands as BD
from q2 import word_ids
from q3 import jwalk
from q4 import tour_codes


def one(i, order, S64):
    b = B.load(i, "x1")
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows); n = b.n
    w = word_ids(b, t, lens)
    srt, nxt, wst, wl = BD.first_return(b, mask)
    rank = np.full(n, -1, np.int64); rank[srt] = np.arange(m)
    r = rank[rows]
    w_r = np.empty(m, np.int64); w_r[r] = w
    cont = np.zeros(m, bool)
    cont[1:] = (w_r[1:] == w_r[:-1]) & (nxt[1:] == nxt[:-1] + 1)
    band_r = np.cumsum(~cont) - 1
    Bn = int(band_r.max()) + 1
    nR = np.empty(m, np.int64); nR[r] = np.roll(r, -1)
    tb = band_r[nR]
    up = np.unique(band_r * Bn + tb)
    fan = np.bincount(up // Bn, minlength=Bn)
    same_tb = np.ones(m, bool); same_tb[1:] = tb[1:] == tb[:-1]
    transl = np.ones(m, bool); transl[1:] = nR[1:] == nR[:-1] + 1
    bad = cont & ~(same_tb & transl)
    badb = np.bincount(band_r[bad], minlength=Bn) > 0
    coh_t = (~badb[band_r])[r]                      # per visit in text order
    runs = int(np.count_nonzero(np.diff(np.concatenate(([0], coh_t.astype(np.int8)))) == 1))
    byte, lit, anchor_t = tour_codes(i)
    p = np.empty(256, np.int64); p[np.array(order)] = np.arange(256)
    nb = np.roll(byte, -1); nl = np.roll(lit, -1)
    elig = lit & nl & (p[byte] < p[nb])
    inS = np.zeros(256, bool); inS[np.array(S64)] = True
    elig64 = elig & inS[byte] & inS[nb]
    return dict(id=i, m=m, coh=int(coh_t.sum()), coh_runs=runs, bands=Bn, fan1_bands=int((fan == 1).sum()),
                elig=int(elig.sum()), elig64=int(elig64.sum()), jw_pi64=jwalk(elig64, anchor_t))


if __name__ == "__main__":
    if sys.argv[1] == "fit":
        cnt = np.zeros(256, np.int64)
        for i in map(int, sys.argv[2:]):
            byte, lit, _ = tour_codes(i)
            cnt += np.bincount(byte[lit], minlength=256)
        S = [int(x) for x in np.argsort(-cnt)[:64]]
        print(json.dumps(dict(S64=S, covered=float(cnt[S].sum() / cnt.sum()))))
    else:
        order = json.load(open(HERE + "/pi.json"))["order"]
        S64 = json.load(open(HERE + "/s64.json"))["S64"]
        for i in map(int, sys.argv[1:]):
            print(json.dumps(one(i, order, S64)), flush=True)
