"""R9 f2-lite-in-frame, census 2: the invented acquisition "chain-end registration" (CER), simulated faithfully.

Mechanism (decoder view, Open frame; D = R-rank = link index):
  - twin(d): rows d, d+1 (D-adjacent retained rows) emit the same word and have D-adjacent successors
    (content twin; the decoder test is links[d+1] == links[d] + 1, same code + consecutive next; R1 cylinder-copies
    bounds the difference by 0.06% of m). Anchor rows (lane mode) break twins: the neighbour's sentinel link fails
    the compare.
  - A chased (walked) visit at row a tracks two pair segments: U = (a, a+1), L = (a-1, a). A segment is the run of
    consecutive walked visits whose pair is twin. When it ends (pair not twin, the walker copies, or the walker's
    lane segment ends) and its length h >= THETA visits, the walker REGISTERS one record
        (partner start row, h, source code position, resume row = partner row at the first non-twin pair)
    and flags the partner row (overwrites the partner's link word; K-sparse: also at depths K, 2K, ...).
  - A visit at row a whose link word carries a flag registered at an EARLIER execution tick copies h visits of words
    (the partner's words for h consecutive steps = the target's own next h words, by the twin chain) and resumes at
    the recorded row (translation resume: no select).
  - Skipped (copied) rows are never walked, so they register nothing (R1 cylinder-copies check).
Modes: 'text' = one lane in text order (upper bound on readiness); 'lanes' = Open's split (96 anchors, 12/8 lanes,
segments taken in index order, one action per lane per tick, copies take one tick, registration visible from the
next tick).  ANALYSIS ORACLES used for counting only: sa (times, lane schedule), lcp (word equality), the LZ77
parse (overlap with >= 64 B phrases).
Usage: python3 census2.py MODE THETA K ID ... > out.jsonl     (K = 0 means start-only flags)
"""
import heapq
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
sys.path.insert(0, HERE)
import blocks as B  # noqa: E402
from census1 import tour_D, NANCH  # noqa: E402


def twins(b, rows, nxD, wlD):
    m = len(rows)
    idx = rows + 1
    mins = np.minimum.reduceat(b.lcp, idx[:-1])[:m - 1] if m > 1 else np.zeros(0, np.uint32)
    # reduceat's last segment runs to the end of the array; recompute it exactly
    if m > 1:
        mins[-1] = b.lcp[idx[-2]:idx[-1]].min()
    tw = np.zeros(m, bool)  # tw[d] = pair (d, d+1)
    ok = (nxD[1:] == nxD[:-1] + 1) & (wlD[1:] == wlD[:-1]) & (mins.astype(np.int64) >= wlD[:-1])
    tw[:m - 1] = ok
    return tw


class Sim:
    def __init__(self, m, tw, theta, K):
        self.tw = tw
        self.theta = theta
        self.K = K
        self.reg = {}           # partner D-row -> list of (h, src_tour_idx, resume_row, tick, src_lane_seg)
        self.stats = dict(copies=0, skipped=0, registrations=0, flags=0, used_records=set())
        self.walked = np.zeros(m, bool)

    def register(self, seg, end_partner_row, tick, segid):
        # seg = dict(start_i, partners[list], h)
        h = seg['h']
        if h < self.theta:
            return
        self.stats['registrations'] += 1
        rid = (seg['start_i'], seg['side'])
        P = seg['partners']
        depths = [0] if self.K == 0 else list(range(0, h, self.K))
        for dpt in depths:
            rem = h - dpt
            if rem < self.theta:
                break
            self.stats['flags'] += 1
            self.reg.setdefault(P[dpt], []).append((rem, seg['start_i'] + dpt, end_partner_row, tick, segid, rid,
                                                    seg['tour'][dpt] if seg['tour'] is not None else None))


def run_text(b, order, nxD, wlD, tw, theta, K):
    m = len(order)
    sim = Sim(m, tw, theta, K)
    segs = {'U': None, 'L': None}
    i = 0
    copies = []
    while i < m:
        a = order[i]
        best = None
        for rec in sim.reg.get(a, ()):
            if rec[3] < i and (best is None or rec[0] > best[0]):
                best = rec
        if best is not None:
            # end own segments first
            for sd in ('U', 'L'):
                if segs[sd] is not None:
                    pr = a + 1 if sd == 'U' else a - 1
                    sim.register(segs[sd], pr, i, 0)
                    segs[sd] = None
            h = best[0]
            h = min(h, m - i)
            copies.append((i, h, best[1], best[5], 0, 0, best[2]))
            i += h
            continue
        sim.walked[a] = True
        for sd, pr, t in (('U', a + 1, tw[a] if a + 1 < m else False), ('L', a - 1, tw[a - 1] if a >= 1 else False)):
            sg = segs[sd]
            if t:
                if sg is None:
                    segs[sd] = dict(start_i=i, partners=[pr], h=1, side=sd, tour=None)
                else:
                    sg['partners'].append(pr)
                    sg['h'] += 1
            elif sg is not None:
                sim.register(sg, pr, i, 0)
                segs[sd] = None
        i += 1
    return sim, copies


def run_lanes(b, order, nxD, wlD, tw, theta, K, mask_rows):
    m = len(order)
    root = int(np.searchsorted(mask_rows, b.p))
    bits = int(np.ceil(np.log2(max(m, 2))))
    lanes = 12 if bits in (17, 18) else 8
    anchors = [(root + i * m // NANCH) % m for i in range(NANCH)]
    isanc = np.zeros(m, bool)
    isanc[anchors] = True
    tw = tw.copy()
    tw[isanc] = False                 # walker at an anchor row: its segment ends there
    tw[np.flatnonzero(isanc) - 1] = False  # partner is an anchor (sentinel link fails the compare)
    pos = np.empty(m, np.int64)
    pos[order] = np.arange(m)
    sim = Sim(m, tw, theta, K)
    nxt_seg = 0
    state = []
    for l in range(lanes):
        state.append(None)
    copies = []
    tick = 0
    PAGE = int(os.environ.get('PAGE', '0'))   # registration visible only when the walker's code page completes

    def vis(s):
        return tick if PAGE == 0 else tick + (PAGE - s['codes'] % PAGE)

    def start_seg(l):
        nonlocal nxt_seg
        if nxt_seg >= NANCH:
            state[l] = None
            return
        j = nxt_seg
        nxt_seg += 1
        state[l] = dict(seg=j, i=int(pos[anchors[j]]), first=True, segs={'U': None, 'L': None},
                        codes=state[l]['codes'] if state[l] is not None else 0)

    for l in range(lanes):
        start_seg(l)
    taken = 0
    while any(s is not None for s in state):
        for l in range(lanes):
            s = state[l]
            if s is None:
                continue
            i = s['i'] % m
            a = order[i]
            if isanc[a] and not s['first']:
                # reached another anchor: segment ends; flush tracking
                for sd in ('U', 'L'):
                    if s['segs'][sd] is not None:
                        pr = a + 1 if sd == 'U' else a - 1
                        sim.register(s['segs'][sd], pr, vis(s), s['seg'])
                start_seg(l)
                s = state[l]
                if s is None:
                    continue
                i = s['i'] % m
                a = order[i]
            s['first'] = False
            best = None
            for rec in sim.reg.get(a, ()):
                if rec[3] < tick and (best is None or rec[0] > best[0]):
                    best = rec
            if best is not None:
                for sd in ('U', 'L'):
                    if s['segs'][sd] is not None:
                        pr = a + 1 if sd == 'U' else a - 1
                        sim.register(s['segs'][sd], pr, vis(s), s['seg'])
                        s['segs'][sd] = None
                h = best[0]
                s['codes'] += 1
                copies.append((i, h, best[6], best[5], s['seg'], best[4], best[2]))
                s['i'] = i + h
                taken += h
                continue
            sim.walked[a] = True
            taken += 1
            s['codes'] += 1
            for sd, pr, t in (('U', a + 1, tw[a] if a + 1 < m else False),
                              ('L', a - 1, tw[a - 1] if a >= 1 else False)):
                sg = s['segs'][sd]
                if t:
                    if sg is None:
                        s['segs'][sd] = dict(start_i=i, partners=[pr], h=1, side=sd, tour=[i])
                    else:
                        sg['partners'].append(pr)
                        sg['tour'].append(i)
                        sg['h'] += 1
                elif sg is not None:
                    sim.register(sg, pr, vis(s), s['seg'])
                    s['segs'][sd] = None
            s['i'] = i + 1
        tick += 1
    return sim, copies, dict(lanes=lanes, ticks=tick, taken=taken)


def main():
    mode, theta, K = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    for bid in [int(x) for x in sys.argv[4:]]:
        b = B.load(bid)
        mask, rows, tD, order, nxD, wlD = tour_D(b)
        m = len(rows)
        tw = twins(b, rows, nxD, wlD)
        t_ret = tD[order]
        wl = wlD[order]
        longv = wl > 16
        cw = np.concatenate(([0], np.cumsum(wl)))
        # >= 64 B LZ77 visit set (OPL hybrid, groups) for overlap
        z = np.load(os.path.join(ROOT, 'rounds', 'R1', 'checks', 'oracle-price-list', 'out', f'lz77_b{bid:03d}.npz'))
        st, ln = z['st'], z['ln']
        idx = np.flatnonzero((ln > 0) & (ln >= 64))
        newg = np.ones(len(idx), bool)
        newg[1:] = idx[1:] != idx[:-1] + 1
        gid = np.cumsum(newg) - 1
        gs = st[idx[newg]]
        ge = np.zeros(gid[-1] + 1, np.int64)
        np.maximum.at(ge, gid, st[idx] + ln[idx])
        g = np.searchsorted(gs, t_ret, side='right') - 1
        gg = np.where(g >= 0, g, 0)
        in64 = (g >= 0) & (t_ret >= gs[gg]) & (t_ret + wl <= ge[gg])
        extra = {}
        if mode == 'text':
            sim, copies = run_text(b, order, nxD, wlD, tw, theta, K)
        else:
            sim, copies, extra = run_lanes(b, order, nxD, wlD, tw, theta, K, rows)
        skip = np.zeros(m, bool)
        hs, byts, rev = [], [], 0
        for c in copies:
            i0, h = c[0], c[1]
            ii = (np.arange(i0, i0 + h)) % m
            skip[ii] = True
            hs.append(h)
            byts.append(int(wl[ii].sum()))
            if mode != 'text' and c[2] is not None:
                rev += int(t_ret[c[2] % m] > t_ret[i0 % m])   # walker later in text than target
        # oracle verification of every copy: words equal and translation resume row exact
        bad_bytes = bad_resume = 0
        T = b.T
        for c in copies:
            i0, h, sidx, rrow = c[0], c[1], c[2], c[6]
            ii = (np.arange(i0, i0 + h)) % m
            nb = int(wl[ii].sum())
            ta, tb = int(t_ret[i0 % m]), int(t_ret[sidx % m])
            xa = T[(ta + np.arange(nb)) % b.n]
            xb = T[(tb + np.arange(nb)) % b.n]
            bad_bytes += int(not np.array_equal(xa, xb))
            bad_resume += int(order[(i0 + h) % m] != rrow)
        dists = []
        for c in copies:
            dists.append(abs(int(t_ret[c[0] % m]) - int(t_ret[c[2] % m])))
        L1, L2, LONG_REF = 32 * 1024, 256 * 1024, 99.8
        bb = np.array(byts if byts else [0]); dd = np.array(dists if dists else [0])
        lc = np.select([bb <= 16, bb <= 32, bb <= 64], [0, 1, 2], 3)
        dc = np.select([dd <= L1, dd <= L2], [0, 1], 2)
        hist = np.zeros((4, 3), np.int64)
        if copies:
            np.add.at(hist, (lc, dc), 1)
        long_excess = float(np.maximum(bb[bb > 64] - LONG_REF, 0).sum()) if copies else 0.0
        hs = np.array(hs if hs else [0])
        byts = np.array(byts if byts else [0])
        # chain census (pairs and maximal twin chains along the tour, before simulation)
        out = dict(id=bid, mode=mode, theta=theta, K=K, m=m, twins=int(tw.sum()),
                   copies=len(copies), skipped=int(skip.sum()), skipped_long=int((skip & longv).sum()),
                   skipped_bytes=int(wl[skip].sum()), in64=int(in64.sum()), in64_long=int((in64 & longv).sum()),
                   skipped_in64=int((skip & in64).sum()), skipped_out64=int((skip & ~in64).sum()),
                   registrations=sim.stats['registrations'], flags=sim.stats['flags'],
                   walked=int(sim.walked.sum()), h_mean=float(hs.mean()), h_med=float(np.median(hs)),
                   bytes_per_copy_mean=float(byts.mean()),
                   copies_bytes_ge64=int((byts >= 64).sum()), copies_reversed=rev,
                   bad_bytes=bad_bytes, bad_resume=bad_resume, hist=hist.tolist(), long_excess=long_excess,
                   h_hist=np.histogram(hs, bins=[0, 2, 4, 8, 16, 32, 64, 128, 1 << 30])[0].tolist(), **extra)
        print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main()
