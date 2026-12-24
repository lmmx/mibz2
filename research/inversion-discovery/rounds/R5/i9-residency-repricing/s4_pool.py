#!/usr/bin/env python3
"""s4_pool: pool the s4 tour-tier census (s4_tour_tiers.jsonl) over its blocks, weights = m x class share.
Tier prices rand_hop_mlp_open_l1/l2/l3 0.67/1.33/4.45 (i9p:4954-4968, 10T).  Only class FACTORS (class ns / all ns)
are used downstream: the 12-lane model's absolute miss rates run ~25% above footprint-233.tsv (block 1: 0.4395/0.126
vs 0.3508/0.1011 at 32 KiB/256 KiB)."""
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else 's4_tour_tiers.jsonl')]
print('blocks', [r['id'] for r in rows], 'm', sum(r['m'] for r in rows))
M = sum(r['m'] for r in rows); base = None
for c in ['all', 'twin', 'rep64', 'lit', 'rest']:
    w = [r['m'] * r[c]['share'] for r in rows]; W = sum(w)
    t = [sum(wi * r[c][k] for wi, r in zip(w, rows)) / W for k in ('L1', 'L2', 'L3')]
    ns = 0.67 * t[0] + 1.33 * t[1] + 4.45 * t[2]; base = base or ns
    print(f'{c:6s} share {W/M:.4f}  L1 {t[0]:.4f} L2 {t[1]:.4f} L3 {t[2]:.4f}  ns {ns:.4f}  factor {ns/base:.3f}')
print('per-block miss@32K / miss@256K:', [(r['id'], round(r['miss32_all'], 3), round(r['miss256_all'], 3)) for r in rows])
