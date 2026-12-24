#!/usr/bin/env python3
"""Branch-outcome model for the copy loop (checker for R1 oracle-price-list). Build-free proxy, NOT a
measurement: replays each block's exact LZ77 record stream (out/lz77_bNNN.npz from lz77_indep.py) through
two textbook predictors (per-branch 2-bit bimodal; gshare with 14 bits of global history over this loop's
own branches, 2^16 two-bit counters) for three loop designs, and counts mispredicts.
  D1  l<=16 ? copy16 : l<=32 ? copy32 : l<=64 ? copy64 : long      (the candidate's classes)
  D2  l<=32 ? copy32 : l<=64 ? copy64 : long                        (16-B class merged into 32 B)
  D3  l<=64 ? copy64 : long
plus the guard d < width (overlap / not-yet-written source) as one more branch in every design, and the
literal test. The candidate charges one mispredict per 17-64 B phrase (and none for <= 16 B); long
phrases (> 64 B) pay the measured long visit (9.43 ns), taken here to include their own mispredict.
Usage: python3 branch_sim.py ID ... -> out/branch_sim.jsonl
"""
import json, os, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))


class Bimodal:
    def __init__(self):
        self.t = {}

    def step(self, pc, taken):
        c = self.t.get(pc, 2)
        miss = (c >= 2) != taken
        self.t[pc] = min(3, c + 1) if taken else max(0, c - 1)
        return miss


class Gshare:
    def __init__(self, hbits=14, tbits=16):
        self.h, self.hm, self.tm = 0, (1 << hbits) - 1, (1 << tbits) - 1
        self.t = bytearray([2]) * (1 << tbits)

    def step(self, pc, taken):
        i = ((self.h << 2) ^ (pc * 0x9E37)) & self.tm
        c = self.t[i]
        miss = (c >= 2) != taken
        self.t[i] = min(3, c + 1) if taken else max(0, c - 1)
        self.h = ((self.h << 1) | int(taken)) & self.hm
        return miss


def simulate(ln, d, design, P):
    miss = 0
    for l, dd in zip(ln, d):
        lit = l == 0
        miss += P.step(1, lit)
        if lit:
            continue
        if design == 'D1':
            widths = (16, 32, 64)
        elif design == 'D2':
            widths = (32, 64)
        else:
            widths = (64,)
        cls = None
        for k, w in enumerate(widths):
            le = l <= w
            miss += P.step(10 + k, le)
            if le:
                cls = w
                break
        width = cls if cls is not None else 32
        miss += P.step(20, dd < width)          # overlap / unwritten-source guard
    return miss


if __name__ == '__main__':
    out = open(os.path.join(HERE, 'out', 'branch_sim.jsonl'), 'a')
    for a in sys.argv[1:]:
        i = int(a)
        z = np.load(os.path.join(HERE, 'out', f'lz77_b{i:03d}.npz'))
        st, ln, sr = z['st'], z['ln'], z['sr']
        d = np.where(ln > 0, st - sr, 1 << 30)
        lnl, dl = ln.tolist(), d.tolist()
        o = dict(id=i, z=len(lnl), n17_64=int(((ln > 16) & (ln <= 64)).sum()), n_gt64=int((ln > 64).sum()),
                 n17_32=int(((ln > 16) & (ln <= 32)).sum()), n33_64=int(((ln > 32) & (ln <= 64)).sum()),
                 n_le16=int(((ln >= 1) & (ln <= 16)).sum()), n_le32=int(((ln >= 1) & (ln <= 32)).sum()),
                 n_le64=int(((ln >= 1) & (ln <= 64)).sum()))
        for design in ('D1', 'D2', 'D3'):
            o[f'{design}_bimodal'] = simulate(lnl, dl, design, Bimodal())
            o[f'{design}_gshare'] = simulate(lnl, dl, design, Gshare())
        out.write(json.dumps(o) + '\n'); out.flush()
        print(o, flush=True)
