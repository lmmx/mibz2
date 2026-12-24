#!/usr/bin/env python3
"""Ceilings for the seed's lever, using the candidate's x1 anchors and price rows (map/prices.md s3/s4/s5;
pf control share 6.40 ns = candidate PF loop/LIT; put 5.55 + ~20 B x 0.095). Shares from MY fresh 7 blocks."""
import json
T = {}
for l in open('indep7.jsonl'):
    d = json.loads(l)
    for k, v in d.items():
        if isinstance(v, int) and k != 'id': T[k] = T.get(k, 0) + v
S = 2668970; BAR = 8.05; F = 5.327; CTL = 6.40; PUT = 5.55 + 20 * 0.095; CMP = 0.282
sh = {k: T[k] / T['steps'] for k in ('SS', 'dSS', 'ST', 'EN', 'LIT', 'dIS', 'dSR', 'dIR', 'd2')}
x1 = {k: v * S for k, v in sh.items()}
fold_seal = 0.86  # candidate: fold 0.62 + seal 0.23 (ms x1)
print('shares (fresh 7):', {k: round(v, 4) for k, v in sh.items()})
print('x1:', {k: int(v) for k, v in x1.items()})
def rep(name, F_ms, PF_ms):
    print(f'{name:58s} F {F_ms:6.2f} ms ({F_ms/BAR:.2f} bar)   PF {PF_ms:6.2f} ms ({PF_ms/BAR:.2f} bar)')
# a) IH (LIT folded), recomputed
rep('IH: LIT folded', x1['LIT'] * F / 1e6 - fold_seal, x1['LIT'] * CTL / 1e6 - fold_seal)
# b) SS unchanged family ceiling: LIT and ST/EN all free, + C1 at VM cap (F 1.15 / PF 1.73)
rep('SS=puts family ceiling (LIT+ST+EN free, C1 VM cap)', (x1['LIT'] + x1['ST'] + x1['EN']) * F / 1e6 - fold_seal + 1.15,
    (x1['LIT'] + x1['ST'] + x1['EN']) * CTL / 1e6 - fold_seal + 1.73)
# c) ideal: SS at k*dSS, ST/EN at distinct counts, LIT free, zero selection cost, no C1
for k in (1.0, 1.30, 1.33, 1.39):
    dss_saved = x1['SS'] - k * x1['dSS']
    st_saved = (x1['ST'] - x1['dIS']) + (x1['EN'] - x1['dSR'])
    Fm = (dss_saved + st_saved + x1['LIT']) * F / 1e6 - fold_seal
    PFm = (dss_saved * (CTL + PUT) + (st_saved + x1['LIT']) * CTL) / 1e6 - fold_seal
    rep(f'ideal zero-selection, SS = {k:.2f} dSS', Fm, PFm)
    # selection budget per remaining event that would leave exactly the bar
    ev = k * x1['dSS'] + x1['dIS'] + x1['dSR']
    print(f'   selection allowance to stay at bar: F {(Fm-BAR)*1e6/ev:+.2f} ns/event, PF {(PFm-BAR)*1e6/ev:+.2f} ns/event'
          f'  (census online orders measured 159.6-831 ns/step)')
