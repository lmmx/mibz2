"""Independent recount on captured blocks (runs + p only; T used ONLY to check the decoded output).
Per block: plain P8 (steps, lookups, bands), prefix reuse (own, reused, adjacency split, bands reusing, full reuse),
terminal reuse variant, lane segments (static S equal-R-row segments: lost reuse and own-work imbalance), cache
traffic, scan entries, r distribution; checks: band count == block-costs.tsv bands, m == block-costs m,
P8 bands == reuse bands, chase output == captured T.  Usage: python3 recount.py ID ..."""
import sys, json, csv, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/post-p8-residual')
import blocks as B
import p8ref as P

costs = {}
with open('/home/user/mibz2/research/cost-map/results/block-costs.tsv') as f:
    for r in csv.DictReader(f, delimiter='\t'):
        costs[int(r['block'])] = r

def segs_for(col, S):
    Rrows = np.flatnonzero(col.R)
    cut = [int(Rrows[(k * len(Rrows)) // S]) for k in range(1, S)]
    return cut

for a in sys.argv[1:]:
    t0 = time.time()
    bid = int(a)
    b = B.load(bid)
    col = P.Col(b.L, b.p, 16)
    b0, c0 = P.simulate(col, per_band=True)
    b1, c1 = P.simulate(col, reuse=True, per_band=True)
    b2, c2 = P.simulate(col, reuse=True, term_reuse=True, per_band=True)
    out = P.chase_output(col, b1)
    ok_T = out == b.T.tobytes()
    cm = costs[bid]
    res = dict(block=bid, n=b.n, m=col.stats['m'], m_costs=int(cm['m']), bands=c0['bands'], bands_costs=int(cm['bands']),
               strips=col.stats['thick'], strips_costs=int(cm['strips']), pieces=col.stats['pieces'],
               steps=c0['steps'], lookups_p8=c0['lookups'], word_bytes=c0['word_bytes'],
               own=c1['own'], reused=c1['reused'], ratio_own=c1['own'] / max(1, c0['steps']),
               adj_reused=c1['adj_reused'], gap_reused=c1['gap_reused'],
               bands_reuse=c1['bands_reuse'], bands_full=c1['bands_full'],
               lookups_reuse=c1['lookups'], term_reused=c2['term_reused'], lookups_term=c2['lookups'],
               scan_entries=c1['scan_entries'], cache_new=c1['cache_new'], cache_shift=c1['cache_shift'],
               r_hist=c1['reuse_r_hist'],
               eq_bands=(b0 == b1 == b2), ok_T=ok_T)
    # band word classes
    W = np.array([pb[1] for pb in c0['per_band']])
    res['bands_lit'] = int((W == 1).sum()); res['bands_long'] = int((W > 16).sum())
    res['long_bands_costs'] = int(cm['bands_long'])
    # bands with r > 0 split by word class; mispredict-relevant: bands that enter a reuse scan with >= 1 cached step
    pb1 = c1['per_band']
    r_arr = np.array([q[2] for q in pb1]); w_arr = np.array([q[1] for q in pb1])
    res['bands_cache_nonempty'] = int(sum(1 for k in range(1, len(pb1)) if pb1[k - 1][1] >= 2))
    res['long_reuse_frac_ge_075'] = float(np.mean((r_arr[w_arr > 16] / (w_arr[w_arr > 16] - 1)) >= 0.75)) if (w_arr > 16).any() else 0.0
    # lanes: static segments
    lanes = {}
    for S in (8, 16, 64):
        cut = segs_for(col, S)
        bS, cS = P.simulate(col, reuse=True, seg_starts=cut, per_band=True)
        assert bS == b1
        # own lookups per segment
        xs = np.array([q[0] for q in cS['per_band']]); lk = np.array([q[3] for q in cS['per_band']])
        seg = np.searchsorted(np.array(cut), xs, side='right')
        per = np.bincount(seg, weights=lk, minlength=S)
        xs0 = np.array([q[0] for q in c0['per_band']]); lk0 = np.array([q[3] for q in c0['per_band']])
        per0 = np.bincount(np.searchsorted(np.array(cut), xs0, side='right'), weights=lk0, minlength=S)
        lanes[S] = dict(own=cS['own'], lost_reuse=c1['reused'] - cS['reused'],
                        imb_reuse=float(per.max() / per.mean()), imb_p8=float(per0.max() / per0.mean()))
    res['lanes'] = lanes
    # dynamic list scheduling (greedy: next unit to the lane that frees first) -> makespan efficiency
    import heapq
    def eff(units, K):
        h = [0.0] * K
        for u in units:
            t = heapq.heappop(h); heapq.heappush(h, t + u)
        return float(sum(units) / (K * max(h)))
    # P8 native: units = R-components (lookups per component), in row order (lane.rs takes next_comp)
    comp_id = np.searchsorted(np.array([c[0] for c in col.comps]), xs0, side='right') - 1
    comp_work = np.bincount(comp_id, weights=lk0, minlength=len(col.comps))
    dyn = dict(p8_comps_K8=eff(comp_work.tolist(), 8), p8_comps_K16=eff(comp_work.tolist(), 16))
    for S in (64, 256, 1024):
        cut = segs_for(col, S)
        bS, cS = P.simulate(col, reuse=True, seg_starts=cut, per_band=True)
        xs = np.array([q[0] for q in cS['per_band']]); lk = np.array([q[3] for q in cS['per_band']])
        per = np.bincount(np.searchsorted(np.array(cut), xs, side='right'), weights=lk, minlength=S)
        dyn[f'reuse_S{S}'] = dict(lost_reuse=c1['reused'] - cS['reused'], own=cS['own'],
                                  eff_K8=eff(per.tolist(), 8), eff_K16=eff(per.tolist(), 16),
                                  max_seg_share=float(per.max() / per.sum()))
    # static S = 8 / 16 lanes (one segment per lane)
    for S in (8, 16):
        cut = segs_for(col, S)
        bS, cS = P.simulate(col, reuse=True, seg_starts=cut, per_band=True)
        xs = np.array([q[0] for q in cS['per_band']]); lk = np.array([q[3] for q in cS['per_band']])
        per = np.bincount(np.searchsorted(np.array(cut), xs, side='right'), weights=lk, minlength=S)
        dyn[f'static_S{S}_eff'] = float(per.sum() / (S * per.max()))
    res['dyn'] = dyn
    res['sec'] = round(time.time() - t0, 1)
    print(json.dumps(res), flush=True)
