"""Exact joint P8-priced effect of LOCAL run-decidable removal rules (whole thin runs), vs Open's R.
Every number is a full recomputation (arsim.analyse) of the rule's mask. Prints per-rule totals over the
given blocks (and per block in out/rules_<tag>.jsonl).
Usage: python3 rules.py TAG ID [ID ...]"""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
from greedy_feats import run_feats

SETS = [('s1.433', 1.433, False), ('s1.15', 1.15, False), ('s1.433+p1', 1.433, True)]


def rule_masks(c, f):
    w = f['w']
    thin = (c.ln <= 16)
    thin[c.prun] = False
    iso, edge = f['iso'], f['edge']
    pcnc = f['pc_thick'] & f['nc_thick']
    imgthin = ~(f['img_thick_lo'] & f['img_thick_hi'])
    wl = np.concatenate(([10**6], c.ln[:-1]))
    wr = np.concatenate((c.ln[1:], [10**6]))
    R = {}
    for k in (5, 9, 13):
        R[f'w>={k}'] = thin & (w >= k)
        R[f'w>={k}&iso'] = thin & (w >= k) & iso
        R[f'w>={k}&(iso|edge)'] = thin & (w >= k) & (iso | edge)
        R[f'w>={k}&pcnc'] = thin & (w >= k) & pcnc
        R[f'w>={k}&imgthin'] = thin & (w >= k) & imgthin
        R[f'w>={k}&aid'] = thin & (w >= k) & f['aid']
        R[f'w>={k}&nbrs<w'] = thin & (w >= k) & (wl < w) & (wr < w)
    R['w>=9&imgthin&(iso|edge)'] = thin & (w >= 9) & imgthin & (iso | edge)
    R['w>=5&imgthin&(iso|edge)'] = thin & (w >= 5) & imgthin & (iso | edge)
    R['w>=9&imgthin|w>=13'] = thin & (((w >= 9) & imgthin) | (w >= 13))
    return R


def main(tag, ids):
    tot = {}
    per = open(f'/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set/out/rules_{tag}.jsonl', 'w')
    msum = 0
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        f = run_feats(c)
        base = S.analyse(c, c.open_mask())
        msum += base['m']
        masks = rule_masks(c, f)
        for nm, rm in masks.items():
            keep = (c.ln <= 16) & ~rm
            a = S.analyse(c, c.mask_from_runs(keep))
            d = {'d_m': a['m'] - base['m'], 'd_long': a['long_visits'] - base['long_visits'],
                 'd_bands': a['bands'] - base['bands'], 'd_steps': a['steps'] - base['steps'], 'd_frags': a['frags'] - base['frags']}
            rec = dict(block=i, rule=nm, runs=int(rm.sum()), **d)
            for sn, st, p1 in SETS:
                rec[sn] = float(S.price(d, st, p1))
            per.write(json.dumps(rec) + '\n')
            t = tot.setdefault(nm, dict(runs=0, d_m=0, d_long=0, d_bands=0, d_steps=0, d_frags=0, **{s[0]: 0.0 for s in SETS}))
            for k in t:
                t[k] += rec[k]
        print(f'# block {i} {time.time()-t0:.1f}s', file=sys.stderr)
    per.close()
    sc = 26567581 / msum
    print(f"m(blocks) = {msum}; x1 scale {sc:.3f}")
    print(f"{'rule':28s} {'runs':>6s} {'d_m%':>6s} {'d_band':>7s} {'d_step':>7s} {'d_long':>7s} " + ' '.join(f'{s[0]+" x1ms":>13s}' for s in SETS))
    for nm, t in tot.items():
        print(f"{nm:28s} {t['runs']:6d} {100*t['d_m']/msum:6.2f} {t['d_bands']:7d} {t['d_steps']:7d} {t['d_long']:7d} " +
              ' '.join(f"{t[s[0]]*sc/1e6:13.2f}" for s in SETS))


if __name__ == '__main__':
    main(sys.argv[1], [int(x) for x in sys.argv[2:]])
