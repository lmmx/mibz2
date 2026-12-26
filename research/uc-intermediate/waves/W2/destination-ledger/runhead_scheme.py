#!/usr/bin/env python3
"""The run-head macro scheme (TRAIN only): text cut at the text positions of BWT run heads.

For a row x >= 1 with L[x] != L[x-1] (a run head), let p = SA[x] (its text time) and phi = SA[x-1] (the time of
its rank predecessor). Between consecutive run-head times p < p' in text order, Phi(t) = Phi(p) + (t - p) and
PLCP[t] = PLCP[p] - (t - p) (the toehold lemma of run-length BWT indexes: inside such a segment every row's
predecessor is the shifted predecessor of the segment start). So the text is r copy segments, each a copy from
Phi(p) of length PLCP[p] (then fresh or continued), whose sources may point forward (Phi(p) > p).

The scheme is attractive because both the source and the length are functions of TEXT position (one predecessor
query over r sorted times, no row resume). This script measures what it would need, on the captures:
  - segments (= run heads incl. row 0 convention), backward sources (Phi(p) < p), forward sources;
  - PLCP[p] against the segment length (whether the copy covers the whole segment);
  - its size against greedy LZ77 z.
The r times, Phi values and PLCP values are SA/LCP SAMPLES: free here (ANALYSIS ORACLES), never free to a decoder.
usage: python3 runhead_scheme.py ORD [ORD ...]     (ORD < 117)
"""
import csv
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools"))
import blocks as B  # noqa: E402


def main():
    prior = {int(r["ord"]): r for r in csv.DictReader(open(HERE / "prior/lz_corpus_train.tsv"), delimiter="\t")}
    for o in map(int, sys.argv[1:]):
        assert o < 117, "TRAIN only"
        b = B.load(o, "x1")
        n = b.n
        L = b.L
        sa = b.sa.astype(np.int64)
        lcp = b.lcp.astype(np.int64)
        x = np.flatnonzero(L[1:] != L[:-1]) + 1          # run heads x >= 1
        p = sa[x]
        phi = sa[x - 1]
        pl = np.minimum(lcp[x], n - p)                    # PLCP at the segment start, linear cap
        order = np.argsort(p)
        ps, phs, pls = p[order], phi[order], pl[order]
        seg = np.diff(np.append(ps, n))                   # segment lengths in text order (last to n)
        back = phs < ps
        cover = pls >= seg                                # copy covers the whole segment
        d = dict(ord=o, n=n, r=int(len(x) + 1), z=int(prior[o]["z"]), segments=int(len(x)),
                 backward=int(back.sum()), forward=int((~back).sum()),
                 cover=int(cover.sum()), short_by=int(np.maximum(seg - pls, 0).sum()),
                 seg_bytes_forward=int(seg[~back].sum()), first_head_time=int(ps[0]))
        print(json.dumps(d), flush=True)


if __name__ == "__main__":
    main()
