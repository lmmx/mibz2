#!/usr/bin/env python3
"""c1: independent recount of the P10 prefix-reuse lookups under the lane schedules the P10-SIMD K-T composition
needs (checker, R5 i9-residency-repricing).  Mechanism inputs only: maximal L runs + primary row (no sa/isa/lcp/T).

Construction mirrors harness/src/bin/lane.rs Fsim::build + simulate_pr (read, not run):
  comps  = maximal row intervals covered by thin runs (w <= 16); p inside a thick run -> its own comp (p, p+1)
  pieces = per byte bucket in F order: thick fragment images [d0, d0+w) (psi: y -> y + pos - d0) and LF(R) gaps
  P8     = per band: fresh walk, one lookup per step incl. the terminal; h = min(ce-x-1, min margin) + 1
  P10    = row-order frame cache with prefix-min margins (simulate_pr), persistent across comps
Variants (what a lane schedule forces):
  P10c   = cache reset at every comp start (a lane owns whole comps, dynamic assignment)
  P10s(X)= comps cut at seeds every X rows (R4 seeding); a unit not at a comp start first walks the band that
           straddles its seed (fresh walk from the seed row, emitted by the previous unit = waste)
Lane schedule: lockstep K lanes, dynamic list scheduling of units in row order; a unit's duration = its lane-steps
(own lookups, except fresh literal bands: one terminal lookup finished in the scalar refill, as R4 K-T).
Paid = K x makespan.  W1 = one block per group; W2 = two blocks share the group (units interleaved by row order)."""
import sys, json, time, heapq
from bisect import bisect_right
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B


def build(b):
    st, ln, by = b.runs()
    st = st.astype(np.int64); ln = ln.astype(np.int64); by = by.astype(np.int64)
    n, p = b.n, b.p
    cnt = np.bincount(by, weights=ln, minlength=256).astype(np.int64)
    cbase = np.concatenate(([0], np.cumsum(cnt)))
    # F start of each run: cbase[c] + rows of byte c before it in L order
    order = np.lexsort((st, by))
    before = np.zeros(len(st), np.int64)
    lo = ln[order]; bo = by[order]
    cs = np.cumsum(lo) - lo
    first = np.concatenate(([True], bo[1:] != bo[:-1]))
    grp_start = np.maximum.accumulate(np.where(first, np.arange(len(bo)), 0))
    before[order] = cs - cs[grp_start]
    d0 = cbase[by] + before
    # fragments (thick, split at p) and comps
    frags = []   # (pos, d0, w, byte)
    comps = []
    ccs = None; cce = None
    for i in range(len(st)):
        s, w, c, dd = int(st[i]), int(ln[i]), int(by[i]), int(d0[i])
        if w <= 16:
            if cce != s:
                if ccs is not None:
                    comps.append((ccs, cce))
                ccs = s
            cce = s + w
        elif s <= p < s + w:
            a = p - s
            if a > 0:
                frags.append((s, dd, a, c))
            if ccs is not None:
                comps.append((ccs, cce))
            comps.append((p, p + 1))
            ccs = None; cce = None
            if a + 1 < w:
                frags.append((p + 1, dd + a + 1, w - a - 1, c))
        else:
            frags.append((s, dd, w, c))
            if ccs is not None:
                comps.append((ccs, cce))
            ccs = None; cce = None
    if ccs is not None:
        comps.append((ccs, cce))
    # pieces per bucket (fragments of byte c are in F order already when sorted by d0)
    fr = sorted(frags, key=lambda f: f[1])
    pend, padd, plfr = [], [], []
    fi = 0
    for c in range(256):
        lo_, hi_ = int(cbase[c]), int(cbase[c + 1])
        if lo_ == hi_:
            continue
        at = lo_
        while fi < len(fr) and fr[fi][1] < hi_:
            pos, dd, w, byte = fr[fi]
            if dd > at:
                pend.append(dd); padd.append(0); plfr.append(True)
            pend.append(dd + w); padd.append(pos - dd); plfr.append(False)
            at = dd + w
            fi += 1
        if hi_ > at:
            pend.append(hi_); padd.append(0); plfr.append(True)
    return comps, pend, padd, plfr, len(frags)


class Sim:
    def __init__(self, pend, padd, plfr):
        self.pend, self.padd, self.plfr = pend, padd, plfr

    def piece(self, y):
        return bisect_right(self.pend, y)

    def walk(self, x):
        """fresh path from row x: list of (row, piece, prefix-min margin); lookups = len"""
        pend, padd, plfr = self.pend, self.padd, self.plfr
        y = x; t = bisect_right(pend, y)
        cy, cp, cpm = [], [], []
        pm = None
        while True:
            mg = pend[t] - y - 1
            pm = mg if pm is None else min(pm, mg)
            cy.append(y); cp.append(t); cpm.append(pm)
            if plfr[t]:
                return cy, cp, cpm
            y = y + padd[t]; t = bisect_right(pend, y)


def run_units(sim, units, reset_each_unit, persistent=True, band_starts=None):
    """units: list of (a, b, ce, is_comp_start).  Bands whose start lies in [a, b).  Returns per-unit stats and
    totals.  persistent: the frame cache survives across units (row-order scalar prb)."""
    pend, padd, plfr = sim.pend, sim.padd, sim.plfr
    cy, cp, cpm = [], [], []
    x0 = 0; c_term = False
    tot = dict(bands=0, own=0, lanesteps=0, waste=0, lit=0, fresh=0, full=0, partial=0, p8=0, long=0)
    per_unit = []
    last_ls = []
    for (a, bnd, ce, cstart) in units:
        u_lane = 0
        lastb = 0
        if reset_each_unit or not persistent:
            cy, cp, cpm = [], [], []; x0 = 0; c_term = False
        x = a
        if not cstart and band_starts is not None and a in band_starts:
            cstart = True          # left margin 0: the seed row starts its own band (no straddler)
            cy, cp, cpm = [], [], []; x0 = 0; c_term = False
        if not cstart:
            # straddling band: fresh walk from the seed row a (waste); its right end is the next own start
            wy, wp, wpm = sim.walk(a)
            tot['waste'] += len(wy); u_lane += len(wy)
            cy, cp, cpm = [v for v in wy], wp, wpm
            x0 = a; c_term = True
            h = min(ce - a - 1, cpm[-1]) + 1
            x = a + h
        while x < bnd:
            g = x - x0
            L = len(cy)
            if L == 0 or cpm[0] < g:
                j = 0
            else:
                lo_, hi_ = 0, L          # first i with cpm[i] < g (cpm non-increasing)
                while lo_ < hi_:
                    mid = (lo_ + hi_) // 2
                    if cpm[mid] >= g:
                        lo_ = mid + 1
                    else:
                        hi_ = mid
                j = lo_
            own = 0
            if j == 0:
                tot['fresh'] += 1
                x0 = x; g = 0
                cy, cp, cpm = [], [], []
                c_term = False
                y = x; t = bisect_right(pend, y)
            elif j == L and c_term:
                tot['full'] += 1
                lastb = 0
                h = min(ce - x - 1, cpm[L - 1] - g) + 1
                tot['bands'] += 1
                tot['long'] += (L > 16)
                x += h
                continue
            else:
                tot['partial'] += 1
                del cy[j:]; del cp[j:]; del cpm[j:]
                c_term = False
                pj = cp[j - 1]
                y = cy[j - 1] + g + padd[pj]
                t = bisect_right(pend, y)
            while True:
                own += 1
                mg = (pend[t] - y - 1) + g
                pm = min(cpm[-1], mg) if cpm else mg
                cy.append(y - g); cp.append(t); cpm.append(pm)
                if plfr[t]:
                    c_term = True
                    break
                y = y + padd[t]; t = bisect_right(pend, y)
            h = min(ce - x - 1, cpm[-1] - g) + 1
            tot['bands'] += 1; tot['own'] += own
            tot['long'] += (len(cy) > 16)
            lit = (j == 0 and own == 1)
            tot['lit'] += lit
            ls = 0 if lit else own
            tot['lanesteps'] += ls; u_lane += ls
            lastb = ls
            x += h
        per_unit.append(u_lane)
        last_ls.append(lastb)
    tot['_last'] = last_ls
    return tot, per_unit


def p8_count(sim, comps, starts=None):
    look = 0; bands = 0; lit = 0; per = []
    for (cs, ce) in comps:
        x = cs; u = 0
        while x < ce:
            cy, cp, cpm = sim.walk(x)
            h = min(ce - x - 1, cpm[-1]) + 1
            look += len(cy); bands += 1
            if starts is not None:
                starts.add(x)
            if len(cy) == 1:
                lit += 1
            else:
                u += len(cy)
            x += h
        per.append(u)
    return dict(bands=bands, look=look, lit=lit, lanesteps=look - lit), per


def seeded_units(comps, X):
    units = []
    for (cs, ce) in comps:
        if X is None or ce - cs <= X:
            units.append((cs, ce, ce, True))
        else:
            a = cs
            while a < ce:
                bnd = min(a + X, ce)
                units.append((a, bnd, ce, a == cs))
                a = bnd
    return units


def makespan(durations, K):
    """dynamic list scheduling in order on K lanes; returns makespan (lane-steps per lane)"""
    h = [0] * K
    heapq.heapify(h)
    for d in durations:
        t = heapq.heappop(h)
        heapq.heappush(h, t + d)
    return max(h)


if __name__ == '__main__':
    out = []
    for bid in map(int, sys.argv[1:]):
        t0 = time.time()
        b = B.load(bid)
        comps, pend, padd, plfr, nfrag = build(b)
        sim = Sim(pend, padd, plfr)
        rec = dict(id=bid, n=b.n, comps=len(comps), frags=nfrag, pieces=len(pend),
                   lfr_pieces=int(sum(plfr)), R=int(sum(ce - cs for cs, ce in comps)))
        p8, p8u = p8_count(sim, comps)
        rec['p8'] = p8
        units0 = seeded_units(comps, None)
        t_nat, _ = run_units(sim, units0, reset_each_unit=False)
        t_comp, u_comp = run_units(sim, units0, reset_each_unit=True)
        rec['p10_native'] = t_nat
        rec['p10_comp_reset'] = t_comp
        rec['p8_unit_lanesteps'] = int(sum(p8u))
        rec['p10c_unit_lanesteps'] = int(sum(u_comp))
        for K in (8, 16):
            rec[f'p8_drain_K{K}'] = round(K * makespan(p8u, K) / max(1, sum(p8u)) - 1, 4)
            rec[f'p10c_drain_K{K}'] = round(K * makespan(u_comp, K) / max(1, sum(u_comp)) - 1, 4)
        rec['p10c_unit_durations'] = u_comp   # for W2 pairing in c1_agg
        rec['p8_unit_durations'] = p8u
        for X in (256, 128, 64):
            us = seeded_units(comps, X)
            ts, uu = run_units(sim, us, reset_each_unit=True)
            d = dict(units=len(us), seeds=sum(1 for u in us if not u[3]), own=ts['own'], waste=ts['waste'],
                     lanesteps=ts['lanesteps'], bands=ts['bands'])
            for K in (8, 16):
                d[f'drain_K{K}'] = round(K * makespan(uu, K) / max(1, sum(uu)) - 1, 4)
            d['durations'] = uu
            rec[f'p10s_X{X}'] = d
        rec['secs'] = round(time.time() - t0, 1)
        print(json.dumps(rec), flush=True)


def chunked_units(comps, X):
    """contiguous row chunks of ~X retained rows: cut at a comp boundary once a chunk holds >= X rows, and inside a
    comp every X rows (a seed).  Returns a list of chunks, each a list of units (a, b, ce, is_comp_start); the frame
    cache persists inside a chunk and resets at its start; a chunk starting mid-comp walks the straddler first."""
    chunks = []; cur = []; acc = 0
    for (cs, ce) in comps:
        if acc >= X and cur:
            chunks.append(cur); cur = []; acc = 0
        a = cs
        while a < ce:
            room = X - acc
            if room <= 0:
                chunks.append(cur); cur = []; acc = 0; room = X
            bnd = min(ce, a + room)
            cur.append((a, bnd, ce, a == cs))
            acc += bnd - a
            a = bnd
    if cur:
        chunks.append(cur)
    return chunks


def run_chunks(sim, chunks, band_starts=None):
    """also returns the left-margin-ownership variant: the band straddling a seed is emitted by the seed's lane
    (it walks it anyway), so the previous chunk drops its own walk of that band (no duplicate)."""
    tot = dict(bands=0, own=0, lanesteps=0, waste=0, lit=0, fresh=0, full=0, partial=0, p8=0, long=0, saved=0)
    dur = []
    prev_last = None
    for ch in chunks:
        t, pu = run_units_chain(sim, ch, band_starts)
        a, bnd, ce, cs = ch[0]
        if (not cs) and not (band_starts is not None and a in band_starts) and prev_last is not None and dur:
            dur[-1] -= prev_last
            tot['saved'] += prev_last
        for k in tot:
            if k in t:
                tot[k] += t[k]
        dur.append(sum(pu))
        prev_last = t['_last'][-1]
    return tot, dur


def run_units_chain(sim, units, band_starts=None):
    """like run_units with a cache persistent across the units of one chunk; only the FIRST unit may need the
    straddler walk (a later mid-comp unit continues the same comp inside the chunk)."""
    first = units[0]
    fixed = [first] + [(a, b, ce, True) for (a, b, ce, cs) in units[1:]]
    # a continuation unit (same comp, not comp start) must not re-walk: mark it as comp-start-like but the cache
    # persists, so its first band is reused normally from the previous unit's last band
    return run_units(sim, fixed, reset_each_unit=False, persistent=True, band_starts=band_starts)
