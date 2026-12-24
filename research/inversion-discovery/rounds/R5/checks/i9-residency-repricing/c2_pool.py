#!/usr/bin/env python3
"""c2_pool: pool c2_tiers.jsonl (weights m x class share); class factors (whole-price and above-floor readings);
V5-D direct flip test (R1 check FINAL direct net 11.21 vs bar 10.58; 4,437,080 saved member link reads at h = 1.605);
validation of the model's absolute miss rates against footprint-233.tsv (chase stage, loads + stores)."""
import json, csv, sys
D = '/home/user/mibz2/research/inversion-discovery/rounds/R5/checks/i9-residency-repricing'
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else f'{D}/c2_tiers.jsonl')]
print('blocks', [r['id'] for r in rows], 'm', sum(r['m'] for r in rows), 'secs', sum(r['secs'] for r in rows))
M = sum(r['m'] for r in rows); base = None
FLOOR, H = 0.933, 1.390   # chase port-6 floor 10T (i9f:56-58), measured 10T chase price
res = {}
for c in ['all', 'twin', 'rep64', 'rep128', 'lit']:
    w = [r['m'] * r[c]['share'] for r in rows]; W = sum(w)
    t = [sum(wi * r[c][k] for wi, r in zip(w, rows)) / W for k in ('L1', 'L2', 'L3')]
    ns = 0.67 * t[0] + 1.33 * t[1] + 4.45 * t[2]
    base = base or ns
    f = ns / base; res[c] = f
    print(f'{c:7s} share {W/M:.4f}  L1 {t[0]:.4f} L2 {t[1]:.4f} L3 {t[2]:.4f}  model ns {ns:.4f}  factor {f:.3f}'
          f'  above-floor factor {(FLOOR + (H - FLOOR) * f) / H:.3f}')
print('per-block factors (twin, rep64, lit):', [(r['id'], round(r['twin']['ns']/r['all']['ns'],3), round(r['rep64']['ns']/r['all']['ns'],3), round(r['lit']['ns']/r['all']['ns'],3)) for r in rows])
print('per-block load L3 share:', [(r['id'], r['lanes'], r['all']['L3']) for r in rows])
for lab, f in (('inventor 0.900', 0.900), ('c2 rep64', res['rep64']), ('c2 rep128', res['rep128'])):
    for mode, ff in (('whole price', f), ('above floor', (FLOOR + (H - FLOOR) * f) / H)):
        corr = 4_437_080 * 1.605 * (1 - ff) / 1e6
        print(f'V5-D direct with {lab:15s} ({mode:11s}): correction -{corr:.2f} -> net {11.21 - corr:.2f} vs bar 10.58 (margin {11.21 - corr - 10.58:+.2f})')
fp = {int(r['block']): r for r in csv.DictReader(open('/home/user/mibz2/research/distillate/results/footprint-233.tsv'), delimiter='\t')
      if r['stage'] == 'chase'}
print('validation vs footprint-233.tsv (chase, loads+stores; model stores miss once per 32 codes):')
for d in rows:
    f = fp[d['id']]; m = d['m']; stores = int(f['stores'])
    miss32 = ((1 - d['all']['L1']) * m + stores / 32) / (m + stores)
    miss256 = (d['all']['L3'] * m + stores / 32) / (m + stores)
    print(f"  {d['id']}: footprint miss@32K {f['miss@32KiB']} miss@256K {f['miss@256KiB']} | model {miss32:.4f} {miss256:.4f}")
print(f'chase floor gap (premium ceiling): 10T (1.390-0.933) x m = {(1.390-0.933)*26_567_581/1e6:.2f} ms; pf (1.433-0.933) x m = {(1.433-0.933)*26_567_581/1e6:.2f} ms')
