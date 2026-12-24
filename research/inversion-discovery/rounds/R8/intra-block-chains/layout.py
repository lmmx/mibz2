#!/usr/bin/env python3
"""Select-table layouts from maximal runs only: bytes per run, slot occupancy, line-termination causes.
psi identity (psi(y) = Lstart + y - Fstart on F-order pieces) asserted on every row of every block.
usage: python3 layout.py ID... > layout.jsonl   (<= 8 ids)
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R8/intra-block-chains")
import ibc  # noqa: E402


def main(ids):
    for i in ids:
        t0 = time.time()
        b = ibc.B.load(i)
        Fs, Ls, w, by, ford = ibc.pieces(b)
        ibc.check_psi(b, Fs, Ls, w)
        r = len(Fs)
        out = dict(block=i, n=b.n, r=r, w1=int((w == 1).sum()), thick=int((w > 16).sum()),
                   wmax=int(w.max()))
        for f in ibc.FORMATS:
            assert ibc.fmt_bits(f) <= 128, f
            k, bo, bl, fl = ibc.FORMATS[f]
            sF, sL, sw, sby, par = ibc.subpieces(Fs, Ls, w, by, (1 << bo) - 1)
            line_of, slot_of, lstart = ibc.pack_lines(sF, sL, sw, sby, f)
            nl = len(lstart)
            occ = np.bincount(np.diff(np.append(lstart, len(sF))), minlength=k + 1)[1:]
            # termination cause of lines with < k slots
            nxt = np.append(lstart[1:], len(sF))
            cause = dict(bucket=0, width=0, ldelta=0, end=0)
            F = sF.tolist(); Lw = sL.tolist(); W = sw.tolist(); B_ = sby.tolist()
            for s0, e0 in zip(lstart.tolist(), nxt.tolist()):
                if e0 - s0 >= k:
                    continue
                if e0 >= len(F):
                    cause["end"] += 1
                elif B_[e0] != B_[s0]:
                    cause["bucket"] += 1
                elif F[e0] + W[e0] - F[s0] > (1 << bo) - 1:
                    cause["width"] += 1
                else:
                    cause["ldelta"] += 1
            out[f] = dict(bits=ibc.fmt_bits(f), sub=len(sF), lines=nl, B_per_run=16 * nl / r,
                          KiB=16 * nl / 1024, slots_mean=len(sF) / nl, occ=occ.tolist(), short_cause=cause)
        out["abs8_KiB"] = 8 * r / 1024
        out["sec"] = round(time.time() - t0, 1)
        print(json.dumps(out), flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]][:8])
