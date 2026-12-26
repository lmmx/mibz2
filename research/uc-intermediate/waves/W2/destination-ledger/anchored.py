#!/usr/bin/env python3
"""Anchor-restricted greedy copy parse (TRAIN only): how many phrases a copy decoder needs if every copy source must
start at one of its OWN earlier phrase starts (the only (row, time) pairs a row-sparse copy decoder holds without
paying for SA samples).

Greedy LZ77 (lz_repro.py) takes, at text position t, the longest earlier factor anywhere (z phrases). Here the source
set is restricted to A_t = {starts of earlier phrases of THIS parse}. Because every anchor has time < t, the longest
match against A_t is attained at the anchor nearest to ISA[t] in rank order on either side (range-min property of
LCP), so the greedy step is exact: l = max(lcp(pred, x), lcp(x, succ)), capped at n - t (linear parse), literal
when l = 0. Output: z_anchor, its literals, and z_anchor / z.

The parse is a COUNT, not a decoder: a decoder would still have to (i) find ISA[t] at each phrase start (resume,
R10), (ii) find the rank-nearest held anchor (a predecessor query over a growing set), and (iii) learn the copy
length l, which is an LCP value it does not hold. ANALYSIS ORACLES: sa, lcp, isa.
usage: python3 anchored.py ORD [ORD ...]     (ORD < 117)
"""
import bisect
import csv
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools"))
sys.path.insert(0, str(HERE))
import blocks as B  # noqa: E402
from lz_repro import sparse_table  # noqa: E402


def main():
    prior = {int(r["ord"]): r for r in csv.DictReader(open(HERE / "prior/lz_corpus_train.tsv"), delimiter="\t")}
    for o in map(int, sys.argv[1:]):
        assert o < 117, "TRAIN only"
        b = B.load(o, "x1")
        n = b.n
        isa = b.isa()
        lv = [x.tolist() for x in sparse_table(b.lcp.astype(np.int32))]

        def rmq(lo, hi):                     # min lcp[lo..hi], lo <= hi
            j = (hi - lo + 1).bit_length() - 1
            a, c = lv[j][lo], lv[j][hi - (1 << j) + 1]
            return a if a < c else c

        isl = isa.tolist()
        anchors = []                         # sorted ranks of earlier phrase starts
        t = 0
        z = lit = 0
        long64 = 0
        while t < n:
            x = isl[t]
            k = bisect.bisect_left(anchors, x)
            l = 0
            if k > 0:
                l = rmq(anchors[k - 1] + 1, x)
            if k < len(anchors):
                l2 = rmq(x + 1, anchors[k])
                if l2 > l:
                    l = l2
            if l > n - t:
                l = n - t
            z += 1
            if l == 0:
                lit += 1
                l = 1
            elif l >= 64:
                long64 += 1
            anchors.insert(k, x)
            t += l
        z0 = int(prior[o]["z"])
        print(json.dumps(dict(ord=o, n=n, z=z0, z_anchor=z, lit_anchor=lit, ge64_anchor=long64,
                              ratio=round(z / z0, 4))), flush=True)


if __name__ == "__main__":
    main()
