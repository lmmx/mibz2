"""aggregate counts*.jsonl -> totals over the sampled blocks and x1 estimates (ratio to the census m)"""
import json, csv
import numpy as np
R = [json.loads(l) for f in ('counts.jsonl', 'counts_b.jsonl') for l in open(f)]
R2 = {json.loads(l)['id']: json.loads(l) for l in open('counts2.jsonl')}
cen = {int(r['block']): r for r in csv.DictReader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'), delimiter='\t') if r['is_open'] == '1'}
M1 = sum(int(r['m']) for r in cen.values()); N1 = sum(int(r['n']) for r in cen.values())
ids = [r['id'] for r in R]
print('blocks', len(R), ids)
tot = {}
def add(k, v): tot[k] = tot.get(k, 0) + v
for r in R:
    for k in ('n', 'r', 'm', 'bands', 'steps', 'long_spells', 'zA', 'zB', 'lz_bad'): add(k, r[k])
    for k, v in r['contA'].items(): add('A.' + k, v)
    for k, v in r['contB'].items(): add('B.' + k, v)
    for L, (V, G, mx, mean) in r['gapsA'].items(): add('gap' + L + '.V', V); add('gap' + L + '.G', G)
    for f, d in r['tour'].items():
        for k, v in d.items():
            if k != 'maxw': add(f + '.' + k, v)
    r2 = R2[r['id']]
    add('delta', r2['delta'])
    for f in ('Roff_a0', 'Roff_a1'):
        for k, v in r2[f].items():
            if k != 'maxw': add(f + '.' + k, v)
n = tot['n']; m = tot['m']
print(f"sample n {n:,} = {n/N1:.4f} of x1; sample m {m:,} = {m/M1:.4f} of x1 m")
# z_A per block vs m: through-origin fit z = a*m + b*n (least squares) for an x1 estimate
zs = np.array([r['zA'] for r in R], float); ms = np.array([r['m'] for r in R], float); ns = np.array([r['n'] for r in R], float)
A = np.stack([ms, ns], 1); coef, *_ = np.linalg.lstsq(A, zs, rcond=None)
pred = A @ coef; rel = np.abs(pred - zs) / zs
zx1 = coef[0] * M1 + coef[1] * N1
print(f"z_A fit: z = {coef[0]:.4f} m + {coef[1]:.5f} n; max rel err {rel.max():.3f}; x1 estimate {zx1:,.0f} (n/z {N1/zx1:.1f}); ratio estimate {tot['zA']/m*M1:,.0f}")
print(f"n/z_A per block: min {min(ns/zs):.1f} max {max(ns/zs):.1f}; sample n/z_A {n/tot['zA']:.2f}")
for k, v in tot.items():
    print(f'{k:28s}{v:>16,.1f}   /n {v/n:8.4f}   /m {v/m:8.4f}   x1(m-ratio) {v/m*M1:>16,.0f}')
