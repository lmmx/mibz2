#!/usr/bin/env python3
"""Rank-dependency facts for LZ77 cuts on the 12 census blocks (ANALYSIS ORACLES sa, lcp, isa):
- is the copy source start s' itself a cut (aligned) / a retained time;
- is a cut's row rank-adjacent (isa[b] +- 1) to the row of an EARLIER cut, or of an earlier retained time;
- for rank-distance-1 copies: how many leading steps the target and source rows stay rank-adjacent (twin
  prefix) relative to the phrase length.
usage: python3 deps.py [ids...] -> results/deps.json
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
sys.path.insert(0, str(HERE))
import blocks as B  # noqa: E402
import ct  # noqa: E402
from lz_census import FIT, HELD  # noqa: E402


def one(i):
    b = B.load(i)
    n = b.n
    isa = b.isa()
    sa = b.sa.astype(np.int64)
    keep = b.open_retained()
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    cp = LPF[st] > 0
    s2 = SRC[st[cp]]
    iscut = np.zeros(n, bool)
    iscut[st] = True
    d = DIST[st[cp]]
    res = dict(id=i, z=int(len(st)), copies=int(cp.sum()))
    res["src_aligned"] = float(iscut[s2].mean())
    res["src_retained"] = float(keep[isa[s2]].mean())
    res["rd1_src_aligned"] = float(iscut[s2[d == 1]].mean())
    # cut rows adjacent to an earlier cut's row / earlier retained time's row
    cuts = st[1:]
    rows = isa[cuts]
    cut_time_of_row = np.full(n, n, np.int64)  # time if the row is a cut row, else n
    cut_time_of_row[isa[st]] = st
    ret_time_of_row = np.where(keep, sa, n)
    adj_cut = np.zeros(len(cuts), bool)
    adj_ret = np.zeros(len(cuts), bool)
    for dlt in (-1, 1):
        rr = rows + dlt
        ok = (rr >= 0) & (rr < n)
        rc = np.where(ok, rr, 0)
        adj_cut |= ok & (cut_time_of_row[rc] < cuts)
        adj_ret |= ok & (ret_time_of_row[rc] < cuts)
    res["cut_adj_earlier_cut"] = float(adj_cut.mean())
    res["cut_adj_earlier_retained"] = float(adj_ret.mean())
    # twin prefix for rank-distance-1 copies
    tt = st[cp][d == 1]
    ss = s2[d == 1]
    ll = ln[cp][d == 1]
    tw = np.zeros(len(tt), np.int64)
    alive = np.ones(len(tt), bool)
    for k in range(int(ll.max())):
        a = alive & (k < ll)
        if not a.any():
            break
        idx = np.flatnonzero(a)
        adj = np.abs(isa[tt[idx] + k] - isa[ss[idx] + k]) == 1
        tw[idx[adj]] += 1
        alive[idx[~adj]] = False
        alive[idx[(k + 1) >= ll[idx]]] = False
    res["rd1_twin_prefix_mean"] = float(tw.mean())
    res["rd1_len_mean"] = float(ll.mean())
    res["rd1_twin_bytes_frac"] = float(tw.sum() / ll.sum())
    res["rd1_twin_full"] = float((tw == ll).mean())
    return res


def main():
    ids = [int(x) for x in sys.argv[1:]] or FIT + HELD
    out = [one(i) for i in ids]
    (HERE / "results" / "deps.json").write_text(json.dumps(out, indent=1))
    W = np.array([r["copies"] for r in out], float)
    Zc = np.array([r["z"] - 1 for r in out], float)
    for k in ("src_aligned", "src_retained", "rd1_src_aligned"):
        print(k, round(float(np.dot(W, [r[k] for r in out]) / W.sum()), 4))
    for k in ("cut_adj_earlier_cut", "cut_adj_earlier_retained"):
        print(k, round(float(np.dot(Zc, [r[k] for r in out]) / Zc.sum()), 4))
    for k in ("rd1_twin_prefix_mean", "rd1_len_mean", "rd1_twin_bytes_frac", "rd1_twin_full"):
        print(k, [round(r[k], 3) for r in out])


if __name__ == "__main__":
    main()
