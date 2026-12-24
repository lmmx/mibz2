#!/usr/bin/env python3
"""Compare the independent LZ77 (out/lz77_indep.jsonl, 233 blocks) with the candidate's all233.jsonl and
aggregate the hazard counts. -> out/compare_all.json"""
import json, os
HERE = os.path.dirname(os.path.abspath(__file__))
cand = {}
for l in open('/home/user/mibz2/research/inversion-discovery/rounds/R1/oracle-price-list/out/all233.jsonl'):
    o = json.loads(l); cand[o['id']] = o
mine = {}
for l in open(os.path.join(HERE, 'out', 'lz77_indep.jsonl')):
    o = json.loads(l); mine[o['id']] = o
assert len(mine) == 233 and set(mine) == set(cand)
agg = dict(blocks=0, n=0, z=0, literals=0, verify_bad=0, mismatch_blocks=[], overlap_d_lt_l=0, patfill_d_lt16=0,
           patfill_d_lt32=0, patfill_d_lt64=0, d_lt16=0, d_lt64=0, d_lt256=0, d_lt1024=0, bytes_overlap=0,
           len1=0, len_le4=0, len_le8=0, long_excess=0.0, r=0, m=0, visits_long=0)
H = [[0] * 3 for _ in range(4)]
for i, o in mine.items():
    c = cand[i]
    same = (o['z'] == c['lz']['z'] and o['literals'] == c['lz']['literals'] and o['hist'] == c['lz']['F1']['hist']
            and abs(o['long_excess'] - c['lz']['F1']['long_excess']) < 1e-6 and o['n'] == c['n'])
    if not same:
        agg['mismatch_blocks'].append(i)
    agg['blocks'] += 1
    for k in ('n', 'z', 'literals', 'verify_bad', 'overlap_d_lt_l', 'patfill_d_lt16', 'patfill_d_lt32', 'patfill_d_lt64',
              'd_lt16', 'd_lt64', 'd_lt256', 'd_lt1024', 'bytes_overlap', 'len1', 'len_le4', 'len_le8'):
        agg[k] += o[k]
    agg['long_excess'] += o['long_excess']
    agg['r'] += c['r']; agg['m'] += c['m']; agg['visits_long'] += c['visits_long']
    for a in range(4):
        for b in range(3):
            H[a][b] += o['hist'][a][b]
agg['hist'] = H
agg['n_over_z'] = round(agg['n'] / agg['z'], 3)
agg['z_over_r'] = round(agg['z'] / agg['r'], 4)
cp = sum(map(sum, H))
agg['copies'] = cp
agg['len_class_share_pct'] = [round(100 * sum(H[a]) / agg['z'], 2) for a in range(4)]
agg['dist_class_share_pct'] = [round(100 * sum(H[a][b] for a in range(4)) / cp, 2) for b in range(3)]
json.dump(agg, open(os.path.join(HERE, 'out', 'compare_all.json'), 'w'), indent=1)
print(json.dumps(agg, indent=1))
