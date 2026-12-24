#!/usr/bin/env python3
"""c4: band-by-band identity of the lane-form P10 variants against fresh P8 walks (checker).  For every band: start x,
height h, word (bytes F[y_0..y_{w-1}]) and successor row psi(y_{w-1}) - x offset must agree between
  P8 (fresh walk per band), P10 native (row-order cache), P10 comp-reset, P10 chunked X=64/256 with left-margin seeds.
Also counts against Open (block-costs.tsv bands, bands_long).  Mechanism inputs only (runs + primary); F bytes come from
the bucket boundaries (cbase), not from T."""
import sys, json, csv
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R5/checks/i9-residency-repricing')
import blocks as B
import c1_p10_lanes as C

costs = {int(r['block']): r for r in csv.DictReader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'), delimiter='\t')}

def bands_p8(sim, comps, fbyte):
    out = {}
    for (cs, ce) in comps:
        x = cs
        while x < ce:
            cy, cp, cpm = sim.walk(x)
            h = min(ce - x - 1, cpm[-1]) + 1
            word = bytes(fbyte(y) for y in cy)
            last = cy[-1]
            out[x] = (h, word, last - x)       # terminal row offset (successor = psi(last) is rigid in the LF(R) block)
            x += h
    return out

def bands_reuse(sim, units, reset, band_starts, fbyte):
    """re-run the P10 frame logic and rebuild each band's word from the frame (rows y - g + g)"""
    pend, padd, plfr = sim.pend, sim.padd, sim.plfr
    from bisect import bisect_right
    out = {}
    cy, cp, cpm = [], [], []; x0 = 0; c_term = False
    for (a, bnd, ce, cstart) in units:
        if reset:
            cy, cp, cpm = [], [], []; x0 = 0; c_term = False
        x = a
        if not cstart and a in band_starts:
            cstart = True; cy, cp, cpm = [], [], []; x0 = 0; c_term = False
        if not cstart:
            cy, cp, cpm = sim.walk(a); x0 = a; c_term = True
            x = a + min(ce - a - 1, cpm[-1]) + 1
        while x < bnd:
            g = x - x0; L = len(cy)
            if L == 0 or cpm[0] < g:
                j = 0
            else:
                lo, hi = 0, L
                while lo < hi:
                    mid = (lo + hi) // 2
                    if cpm[mid] >= g: lo = mid + 1
                    else: hi = mid
                j = lo
            if j == 0:
                x0 = x; g = 0; cy, cp, cpm = [], [], []; c_term = False; y = x; t = bisect_right(pend, y)
            elif j == L and c_term:
                h = min(ce - x - 1, cpm[L - 1] - g) + 1
                out[x] = (h, bytes(fbyte(v + g) for v in cy), cy[-1] + g - x)
                x += h; continue
            else:
                del cy[j:]; del cp[j:]; del cpm[j:]; c_term = False
                y = cy[j - 1] + g + padd[cp[j - 1]]; t = bisect_right(pend, y)
            while True:
                mg = (pend[t] - y - 1) + g
                pm = min(cpm[-1], mg) if cpm else mg
                cy.append(y - g); cp.append(t); cpm.append(pm)
                if plfr[t]:
                    c_term = True; break
                y = y + padd[t]; t = bisect_right(pend, y)
            h = min(ce - x - 1, cpm[-1] - g) + 1
            out[x] = (h, bytes(fbyte(v + g) for v in cy), cy[-1] + g - x)
            x += h
    return out

for bid in map(int, sys.argv[1:]):
    b = B.load(bid)
    comps, pend, padd, plfr, nfrag = C.build(b)
    sim = C.Sim(pend, padd, plfr)
    cnt = np.bincount(b.L, minlength=256); cbase = np.concatenate(([0], np.cumsum(cnt)))
    cb = cbase.tolist()
    from bisect import bisect_right as br
    fbyte = lambda y: br(cb, y) - 1          # F[y] from bucket boundaries
    ref = bands_p8(sim, comps, fbyte)
    starts = set(ref)
    res = dict(id=bid, bands=len(ref), open_bands=int(costs[bid]['bands']),
               long=sum(1 for v in ref.values() if len(v[1]) > 16), open_long=int(costs[bid]['bands_long']))
    variants = {'native': (C.seeded_units(comps, None), False), 'comp_reset': (C.seeded_units(comps, None), True)}
    for X in (64, 256):
        ch = C.chunked_units(comps, X)
        # flatten chunks: reset at chunk start; continuation units inside a chunk keep the cache
        units = []
        for c in ch:
            units.append(('reset',) + c[0])
            units.extend([('keep', a, bb, ce, True) for (a, bb, ce, cs) in c[1:]])
        variants[f'chunk{X}'] = (units, None)
    for name, (units, reset) in variants.items():
        if reset is None:
            out = {}
            # process chunk by chunk
            cur = []
            groups = []
            for u in units:
                if u[0] == 'reset' and cur:
                    groups.append(cur); cur = []
                cur.append(u[1:])
            if cur: groups.append(cur)
            for gu in groups:
                out.update(bands_reuse(sim, gu, False, starts, fbyte))
        else:
            out = bands_reuse(sim, units, reset, starts, fbyte)
        res[name] = 'IDENTICAL' if out == ref else f'DIFF ({len(out)} vs {len(ref)}; {sum(1 for k in ref if out.get(k) != ref[k])} differ)'
    print(json.dumps(res), flush=True)
