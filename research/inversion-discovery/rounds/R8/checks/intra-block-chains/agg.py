import json, glob
rows = [json.loads(l) for f in sorted(glob.glob('/home/user/mibz2/research/inversion-discovery/rounds/R8/checks/intra-block-chains/out_*.jsonl')) for l in open(f)]
seen = {}
for d in rows: seen[d['block']] = d       # latest record per block
keys = ['loads_min', 'loads_blind', 'loads_max', 'loads_actual', 'loads_actual_t2best', 'loads_actual_dir128best',
        'loads_actual_dir64best', 'loads_actual_dir64free', 'rem_eq1_share', 'rem_le2_share', 'loads_actual_rem_gt8', 'actual_1load']
print('| block | r | B/run | ' + ' | '.join(keys) + ' |')
for b, d in sorted(seen.items()):
    print(f"| {b} | {d['r']} | {d['Bpr']:.3f} | " + ' | '.join(f"{d.get('M2_'+k, float('nan')):.3f}" for k in keys) + ' |')
for k in keys:
    ds = [d for d in seen.values() if 'M2_' + k in d]
    w = sum(d['M2_events'] for d in ds)
    print(f"pooled M2 {k}: {sum(d['M2_'+k]*d['M2_events'] for d in ds)/w:.4f} over {len(ds)} blocks")
for k in ('loads_min','loads_blind','loads_actual'):
    ds=list(seen.values()); w=sum(d['seq_events'] for d in ds)
    print(f"pooled seq {k}: {sum(d['seq_'+k]*d['seq_events'] for d in ds)/w:.4f}")
