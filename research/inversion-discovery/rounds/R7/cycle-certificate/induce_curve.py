"""R7 cycle-certificate: induce-then-walk trade-off (class H) on real blocks.

Right-end induction of psi's r-piece IET from width n down to width W (domain [0, W)), then a tour of the
residual first-return map on [0, W) (|D| = W visits if psi is one cycle; the pops so far are the cycles that
avoid D).  For W = n * 2^-k we record (steps, batches, alive pieces).  Event lower bound for the class:
steps + W >= (r - alive) + alive >= r (each induction operation removes <= 1 piece; |D| >= pieces).
Usage: python3 induce_curve.py ID ... > induce_curve.jsonl
"""
from __future__ import annotations

import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import blocks as B  # noqa: E402
import cc  # noqa: E402
from blocks_cert import runs_np  # noqa: E402


def main():
    for i in [int(a) for a in sys.argv[1:]]:
        b = B.load(i)
        runs = runs_np(b.L)
        n, r = b.n, len(runs)
        thr = [n >> k for k in range(0, 21)] + [0]
        rec = {}
        k = [0]

        def trace(steps, batches, W, alive):
            while k[0] < len(thr) and W <= thr[k[0]]:
                rec[k[0]] = (steps, batches, W, alive)
                k[0] += 1

        cyc, steps, batches, divs = cc.rauzy_cycles(runs, trace)
        while k[0] < len(thr):
            rec[k[0]] = (steps, batches, 0, 0)
            k[0] += 1
        rows = []
        for j in range(len(thr)):
            s, bt, W, alive = rec[j]
            rows.append(dict(k=j, W_thr=thr[j], steps=s, batches=bt, W=W, alive=alive,
                             steps_r=s / r, W_r=W / r, alive_r=alive / r, events_r=(s + W) / r))
        print(json.dumps(dict(block=i, n=n, r=r, cycles=cyc, steps=steps, curve=rows)), flush=True)


if __name__ == "__main__":
    main()
