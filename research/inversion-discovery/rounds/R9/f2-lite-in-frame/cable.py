"""R9 f2-lite-in-frame: cable-aware CER (walkers also register partners at D-offsets 2..D inside an unbroken run of
twin pairs, i.e. inside one 16-entry link line at most), single lane in text order (upper bound on readiness),
to bound how much coverage the line-local co-travel family can reach. Oracle use as in census2 (counting only).
Usage: python3 cable.py THETA D ID ... > out.jsonl
"""
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from census1 import tour_D, ROOT  # noqa: E402
from census2 import twins  # noqa: E402
import blocks as B  # noqa: E402


def main():
    theta, D = int(sys.argv[1]), int(sys.argv[2])
    for bid in map(int, sys.argv[3:]):
        b = B.load(bid)
        mask, rows, tD, order, nxD, wlD = tour_D(b)
        m = len(rows)
        tw = twins(b, rows, nxD, wlD)
        # upward / downward unbroken twin run lengths (capped at D)
        up = np.zeros(m, np.int64)
        dn = np.zeros(m, np.int64)
        for a in range(m - 2, -1, -1):
            up[a] = min(D, up[a + 1] + 1) if tw[a] else 0
        for a in range(1, m):
            dn[a] = min(D, dn[a - 1] + 1) if tw[a - 1] else 0
        if os.environ.get('UPONLY'):              # 2 spare link bits spent on an up-side cap in {0,1,2,3}
            dn[:] = 0
        LINE = int(os.environ.get('LINE', '0'))   # caps visible only inside the walker's own 64-B link line
        if LINE:
            off = np.arange(m) % LINE
            up = np.minimum(up, LINE - 1 - off)
            dn = np.minimum(dn, off)
        t_ret = tD[order]
        wl = wlD[order]
        z = np.load(os.path.join(ROOT, 'rounds', 'R1', 'checks', 'oracle-price-list', 'out', f'lz77_b{bid:03d}.npz'))
        st, ln = z['st'], z['ln']
        idx = np.flatnonzero(ln >= 64)
        newg = np.ones(len(idx), bool)
        newg[1:] = idx[1:] != idx[:-1] + 1
        gid = np.cumsum(newg) - 1
        gs = st[idx[newg]]
        ge = np.zeros(gid[-1] + 1, np.int64)
        np.maximum.at(ge, gid, st[idx] + ln[idx])
        g = np.searchsorted(gs, t_ret, side='right') - 1
        gg = np.where(g >= 0, g, 0)
        in64 = (g >= 0) & (t_ret >= gs[gg]) & (t_ret + wl <= ge[gg])
        reg = {}
        segs = {}   # (side, d) -> [start_i, partner_start, h]
        copies = 0
        skip = np.zeros(m, bool)
        regs = 0
        bad = 0
        cb, cd = [], []
        capchg = 0
        prevcap = None
        i = 0
        T = b.T
        while i < m:
            a = order[i]
            best = None
            for rec in reg.get(a, ()):
                if rec[2] < i and (best is None or rec[0] > best[0]):
                    best = rec
            if best is not None:
                for key, sg in segs.items():
                    if sg[2] >= theta:
                        regs += 1
                        reg.setdefault(sg[1], []).append((sg[2], sg[0], i, a + key[0] * key[1]))
                segs = {}
                prevcap = None
                h = min(best[0], m - i)
                # oracle check: target words equal source words; resume row exact
                nb = int(wl[i:i + h].sum())
                ta, tb = int(t_ret[i]), int(t_ret[best[1]])
                bad += int(not np.array_equal(T[(ta + np.arange(nb)) % b.n], T[(tb + np.arange(nb)) % b.n]))
                bad += int((i + h < m) and order[i + h] != best[3])
                skip[i:i + h] = True
                cb.append(nb); cd.append(abs(ta - tb))
                copies += 1
                i += h
                continue
            new = {}
            cc = (int(up[a]), int(dn[a]))
            if prevcap is not None and cc != prevcap:
                capchg += 1
            prevcap = cc
            for sd, cap in ((1, up[a]), (-1, dn[a])):
                for d in range(1, D + 1):
                    key = (sd, d)
                    sg = segs.get(key)
                    if d <= cap:
                        if sg is None:
                            new[key] = [i, a + sd * d, 1]
                        else:
                            sg[2] += 1
                            new[key] = sg
                    elif sg is not None and sg[2] >= theta:
                        regs += 1
                        reg.setdefault(sg[1], []).append((sg[2], sg[0], i, a + sd * d))
            segs = new
            i += 1
        bb, dd = np.array(cb + [0]), np.array(cd + [0])
        bb, dd = bb[:-1], dd[:-1]
        lc = np.select([bb <= 16, bb <= 32, bb <= 64], [0, 1, 2], 3)
        dc = np.select([dd <= 32768, dd <= 262144], [0, 1], 2)
        hist = np.zeros((4, 3), np.int64)
        np.add.at(hist, (lc, dc), 1)
        long_excess = float(np.maximum(bb[bb > 64] - 99.8, 0).sum())
        out = dict(uponly=bool(os.environ.get('UPONLY')), line=int(os.environ.get('LINE', '0')), hist=hist.tolist(), long_excess=long_excess, copies_reversed=0, skipped_bytes=int(wl[skip].sum()),
                   id=bid, theta=theta, D=D, m=m, copies=copies, skipped=int(skip.sum()), in64=int(in64.sum()),
                   skipped_in64=int((skip & in64).sum()), registrations=regs, cap_changes=capchg, walked=int(m - skip.sum()), bad=bad,
                   skipped_long=int((skip & (wl > 16)).sum()))
        print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main()
