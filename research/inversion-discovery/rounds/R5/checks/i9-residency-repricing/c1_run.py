#!/usr/bin/env python3
"""c1_run: per block, P8 / P10 counts and lane-schedule variants (see c1_p10_lanes.py).  Prints one JSON per block."""
import sys, json, time
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R5/checks/i9-residency-repricing')
import blocks as B
import c1_p10_lanes as C

for bid in map(int, sys.argv[1:]):
    t0 = time.time()
    b = B.load(bid)
    comps, pend, padd, plfr, nfrag = C.build(b)
    sim = C.Sim(pend, padd, plfr)
    rec = dict(id=bid, n=b.n, comps=len(comps), frags=nfrag, pieces=len(pend), lfr_pieces=int(sum(plfr)),
               R=int(sum(ce - cs for cs, ce in comps)))
    bst = set()
    p8, p8u = C.p8_count(sim, comps, bst)
    rec['p8'] = p8
    units0 = C.seeded_units(comps, None)
    t_nat, _ = C.run_units(sim, units0, reset_each_unit=False)
    t_nat.pop('_last', None)
    rec['p10_native'] = t_nat
    t_comp, u_comp = C.run_units(sim, units0, reset_each_unit=True)
    t_comp.pop('_last', None)
    rec['p10_comp_reset'] = t_comp
    for K in (8, 16):
        rec[f'p8_comp_drain_K{K}'] = round(K * C.makespan(p8u, K) / max(1, sum(p8u)) - 1, 4)
        rec[f'p10c_comp_drain_K{K}'] = round(K * C.makespan(u_comp, K) / max(1, sum(u_comp)) - 1, 4)
    rec['dur_p8_comp'] = p8u
    rec['dur_p10_comp'] = u_comp
    for X in (64, 128, 256, 512, 1024, 4096):
        ch = C.chunked_units(comps, X)
        t, dur = C.run_chunks(sim, ch, bst)
        d = dict(chunks=len(ch), own=t['own'], lanesteps=t['lanesteps'], waste=t['waste'], saved=t['saved'],
                 bands=t['bands'], fresh=t['fresh'], full=t['full'])
        for K in (8, 16):
            d[f'drain_K{K}'] = round(K * C.makespan(dur, K) / max(1, sum(dur)) - 1, 4)
        d['dur'] = dur
        rec[f'chunk_X{X}'] = d
    rec['secs'] = round(time.time() - t0, 1)
    print(json.dumps(rec), flush=True)
