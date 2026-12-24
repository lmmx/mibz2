#!/usr/bin/env python3
"""bands_walk.py (INV1 cell `bands`): bookkeeping counts for the merged two-order walk that the pre-paired
literal arena (PPL) and the exact-chain fold need, and the band kinds and final nodes they produce.

The merged walk visits the strips in domain order (by from) and in image order (by to) together, in row
order. Per block it reports:
  items      = 2 x strips (each strip once per order)
  switches   = adjacent items in the merged row order that come from different orders (the merge's
               data-dependent choice; a branchy merge pays roughly one mispredict per unpredictable switch)
  exact      = image items whose start coincides with a domain item of equal width (exact chain links)
  pieces     = dgap pieces + igap pieces + literal runs emitted (PPL), and the shipped gap nodes
  chains     = exact chains with >= 2 strips (words of >= 2 bytes to write), absorbed strips, longest chain
  bands      = band kinds (literal / short 1..15 / long >= 16 word bytes before the seal byte), final nodes,
               for shipped, PPL, and PPL after the fold

    python3 bands_walk.py
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bands_census as BC  # noqa: E402
import bands_fold as BF  # noqa: E402
import bands_ppl as BP  # noqa: E402
from load import blocks, load  # noqa: E402


def kinds(bands):
    lit = short = long_ = 0
    for (_k, _d, wd) in bands:
        L = len(wd) - 1
        if L == 0:
            lit += 1
        elif L < 16:
            short += 1
        else:
            long_ += 1
    return lit, short, long_


def walk(B):
    st = np.asarray(B.strips, dtype=np.int64)
    ns = len(st)
    ev = np.concatenate([np.stack([st[:, 0], np.zeros(ns, np.int64)], 1),
                         np.stack([st[:, 1], np.ones(ns, np.int64)], 1)])
    o = np.lexsort((ev[:, 1], ev[:, 0]))
    typ = ev[o, 1]
    switches = int((typ[1:] != typ[:-1]).sum())
    by_from = {int(f): int(w) for f, w in zip(st[:, 0].tolist(), st[:, 2].tolist())}
    exact = sum(1 for t, w in zip(st[:, 1].tolist(), st[:, 2].tolist()) if by_from.get(int(t)) == int(w))
    heads, absorbed, _succ = BF.chains(st.tolist())
    long_chain = max((len(c) for c in heads), default=1)
    chains2 = sum(1 for c in heads if len(c) > 1)
    return dict(items=2 * ns, switches=switches, exact=exact, chains=chains2, absorbed=len(absorbed),
                longest=long_chain)


def main():
    tot = {}
    for b in blocks():
        B = load(b)
        full = BC.shipped(B)
        p = BP.ppl(B)
        vb, _l, _k, _i = BF.reduced(B, lps=False, cf=True)
        pc = BP.ppl(vb)
        w = walk(B)
        fl, fs, fL = kinds(full["bands"])
        cl, cs, cL = kinds(pc["bands"])
        line = dict(tag=f"{b[0]}-b{b[1]}", **w, full_gaps=full["init_nodes"] - len(B.strips),
                    ppl_pieces=p["dg"] + p["ig"] + p["lit_nodes"], cf_pieces=pc["dg"] + pc["ig"] + pc["lit_nodes"],
                    full_final=full["final"], ppl_final=p["final_nodes"], cf_final=pc["final_nodes"],
                    full_lit=fl, full_short=fs, full_long=fL, cf_lit=cl, cf_short=cs, cf_long=cL,
                    full_puts=full["puts"], full_cold=full["cold_puts"], cf_puts=pc["puts"],
                    cf_cold=pc["cold_puts"], full_pb=full["put_bytes"], cf_pb=pc["put_bytes"])
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in line.items():
            if isinstance(v, int):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                tot[b[0]][k] = max(tot[b[0]][k], v) if k == "longest" else tot[b[0]][k] + v
    for t, dd in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in dd.items()))


if __name__ == "__main__":
    main()
