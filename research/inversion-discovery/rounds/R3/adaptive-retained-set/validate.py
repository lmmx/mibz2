"""Validate arsim: (1) Open-R totals vs principal band_sim (47, 359) and block-costs.tsv bands;
(2) per-run marginal formula vs exact recomputation on random candidate runs."""
import sys, json, time, csv
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S

costs = {}
with open('/home/user/mibz2/research/cost-map/results/block-costs.tsv') as f:
    for r in csv.DictReader(f, delimiter='\t'):
        costs[int(r['block'])] = r

def main(ids, nsamp):
    rng = np.random.default_rng(12345)
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        R = c.open_mask()
        base = S.analyse(c, R)
        oc = costs[i]
        mg = S.marginals(c, R)
        okr = np.flatnonzero(mg['ok'])
        samp = rng.choice(okr, size=min(nsamp, len(okr)), replace=False)
        # stratify: add the 30 cheapest by price
        pr = S.price(mg)
        cheap = okr[np.argsort(pr[okr])[:30]]
        samp = np.unique(np.concatenate((samp, cheap)))
        bad = 0
        keys = ['d_m', 'd_bands', 'd_steps', 'd_long', 'd_frags', 'd_vis_lit', 'd_vis_short', 'd_vis_long',
                'd_bands_lit', 'd_bands_short', 'd_bands_long']
        for k in samp:
            keep = np.ones(c.nruns, bool)
            keep[:] = (c.ln <= 16)
            keep[k] = False
            R2 = c.mask_from_runs(keep)
            a2 = S.analyse(c, R2)
            d = {'d_m': a2['m'] - base['m'], 'd_bands': a2['bands'] - base['bands'], 'd_steps': a2['steps'] - base['steps'],
                 'd_long': a2['long_visits'] - base['long_visits'], 'd_frags': a2['frags'] - base['frags']}
            for nm in ('lit', 'short', 'long'):
                d['d_vis_' + nm] = a2['visits_' + nm] - base['visits_' + nm]
                d['d_bands_' + nm] = a2['bands_' + nm] - base['bands_' + nm]
            for kk in keys:
                if int(mg[kk][k]) != int(d[kk]):
                    bad += 1
                    if bad <= 5:
                        print('MISMATCH', i, k, kk, int(mg[kk][k]), int(d[kk]), file=sys.stderr)
                    break
        out = dict(block=i, m=base['m'], m_costs=int(oc['m']), bands=base['bands'], bands_costs=int(oc['bands']),
                   steps=base['steps'], long_visits=base['long_visits'], long_spells_costs=int(oc['long_spells']),
                   frags=base['frags'], strips_costs=int(oc['strips']), components=base['components'],
                   cand_runs=int(mg['cand'].sum()), ok_runs=int(mg['ok'].sum()), selffeed=int(mg['selffeed'].sum()),
                   sampled=int(len(samp)), mismatches=bad, sec=round(time.time() - t0, 1))
        print(json.dumps(out), flush=True)

if __name__ == '__main__':
    nsamp = int(sys.argv[1])
    main([int(x) for x in sys.argv[2:]], nsamp)
