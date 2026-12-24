#!/usr/bin/env python3
"""Aggregate all233.*.jsonl (cob_cost.py) and compare with block-costs.tsv (x1 = 233 Open blocks)."""
import csv, glob, json
rows = [json.loads(l) for f in sorted(glob.glob('all233.*.jsonl')) for l in open(f)]
assert len(rows) == 233 and len({r['id'] for r in rows}) == 233
C = {}
with open('/home/user/mibz2/research/cost-map/results/block-costs.tsv') as f:
    for r in csv.DictReader(f, delimiter='\t'):
        C[int(r['block'])] = r
S = lambda k: sum(r[k] for r in rows)
cm = lambda k: sum(int(C[r['id']][k]) for r in rows)
out = {}
for k in rows[0]:
    if k in ('id',) or isinstance(rows[0][k], bool):
        continue
    out[k] = S(k)
out['all_crossings_eq'] = all(r['crossings_eq_floors_minus_strips'] for r in rows)
out['all_oracle_ok'] = all(r['ok_tile'] and r['ok_map'] and r['ok_len'] for r in rows)
out['blocks_p_in_thick'] = [r['id'] for r in rows if r['p_in_thick']]
out['max_depth_block_max'] = max(r['max_depth'] for r in rows)
md = sorted(r['max_depth'] for r in rows)
out['max_depth_block_med'] = md[len(md) // 2]
out['chain_len_max_block_max'] = max(r['chain_len_max'] for r in rows)
out['bands_eq_costmap_per_block'] = all(r['bands'] == int(C[r['id']]['bands']) for r in rows)
out['bands_short_eq'] = all(r['bands_short'] == int(C[r['id']]['bands_short']) for r in rows)
out['bands_long_eq'] = all(r['bands_long'] == int(C[r['id']]['bands_long']) for r in rows)
out['m_eq'] = all(r['m'] == int(C[r['id']]['m']) for r in rows)
out['strips_eq'] = all(r['n_strips'] == int(C[r['id']]['strips']) for r in rows)
for k in ('steps', 'bands', 'strips', 'init_nodes', 'final_nodes', 'puts', 'put_bytes', 'm'):
    out['costmap_' + k] = cm(k)
out['floors_per_step'] = out['floors'] / out['costmap_steps']
out['floors_per_strip'] = out['floors'] / out['costmap_strips']
out['floors_per_m'] = out['floors'] / out['m']
out['nested_share_of_pieces'] = out['nested_pieces'] / out['pieces']
out['searches_nonroot'] = out['searches'] - out['n_roots']
out['mean_binary_steps_nonroot'] = out['search_log2_sum'] / out['searches_nonroot']
out['mean_span_nonroot'] = out['search_span_sum'] / out['searches_nonroot']
fs = [r['floors'] / int(C[r['id']]['steps']) for r in rows]
fs.sort()
out['floors_per_step_block_min_med_max'] = [round(fs[0], 3), round(fs[len(fs) // 2], 3), round(fs[-1], 3)]
for k, v in out.items():
    print(f'{k}\t{v}')
json.dump(out, open('all233-totals.json', 'w'), indent=1)
