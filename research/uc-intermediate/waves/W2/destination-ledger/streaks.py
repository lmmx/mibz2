#!/usr/bin/env python3
"""Identifier / literal-streak core of the Open tour, and how the copy parse meets it (TRAIN only).

For Open's retained set R (LIMIT 16 + p), the tour visits R in text order; a literal visit is a 1-byte return
word. A literal streak is a maximal run of consecutive literal visits. Long streaks are random-identifier text
(prior census-tour: GUID / SHA-1 streaks of 33-64 visits). For k in (17, 33) this prints, per block:
  visits in literal streaks of length >= k   (each such text byte costs Open one full visit)
  LZ77 phrases that start inside those bytes, and their bytes
so the ledger can state the identifier core both as stepped bytes (a stepping decoder pays >= 1 random access per
byte, P6) and as copy phrases (a copy decoder pays >= 1 acquisition per phrase, C1/C2, R10).
ANALYSIS ORACLES: sa, lcp, T (tour order and the parse).
usage: python3 streaks.py ORD [ORD ...]      (ORD < 117)
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools"))
sys.path.insert(0, str(HERE))
import blocks as B  # noqa: E402
from lz_repro import greedy, lpf  # noqa: E402

KS = (17, 33)


def main():
    for o in map(int, sys.argv[1:]):
        assert o < 117, "TRAIN only"
        b = B.load(o, "x1")
        n = b.n
        rows, t, lens = b.tour(b.open_retained())
        lit = lens == 1
        e = np.flatnonzero(np.diff(np.concatenate(([0], lit.astype(np.int8), [0]))))
        s0, s1 = e[0::2], e[1::2]
        sl = s1 - s0                                   # streak lengths (visits)
        hist = {f"{lo}-{hi}": int(sl[(sl >= lo) & (sl <= hi)].sum())
                for lo, hi in ((1, 1), (2, 4), (5, 16), (17, 32), (33, 64), (65, 10**9))}
        LPF, _, _ = lpf(b.sa, b.lcp)
        st, ln = greedy(LPF)
        d = dict(ord=o, n=n, m=len(rows), lit=int(lit.sum()), streaks=len(sl), lit_in_streak_len=hist, z=len(st))
        for k in KS:
            flag = np.zeros(n, bool)
            for a, c in zip(s0[sl >= k], s1[sl >= k]):
                flag[t[a:c]] = True                    # literal visits are 1 byte: time t covers byte t
            inside = flag[st]
            d[f"vis_ge{k}"] = int(flag.sum())
            d[f"phr_start_ge{k}"] = int(inside.sum())
            d[f"phr_bytes_ge{k}"] = int(ln[inside].sum())
            d[f"phr_short16_ge{k}"] = int((inside & (ln <= 16)).sum())
        print(json.dumps(d), flush=True)


if __name__ == "__main__":
    main()
