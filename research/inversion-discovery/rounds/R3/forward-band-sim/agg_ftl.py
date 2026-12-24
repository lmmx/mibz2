"""Aggregate ftlanes.py outputs.  usage: python3 agg_ftl.py ftl16.jsonl"""
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
E = sum(d['events'] for d in rows)
print('blocks', [d['block'] for d in rows], 'events', E)
print('max critical path (events)', max(d['max_crit'] for d in rows), ' max segment events', max(d['max_seg_events'] for d in rows))
for pol in ('seg_row', 'seg_tall', 'greedy'):
    line = [pol]
    for key in ('c1.5_L7.3', 'c2.5_L7.3', 'c2.5_L10.0', 'c3.5_L10.0'):
        v = sum(d[f'{pol}_{key}_ns_per_ev'] * d['events'] for d in rows) / E
        c = float(key.split('_')[0][1:])
        line.append(f'{key}: {v:.3f} ns/ev (x{v/c:.3f})')
    line.append(f"worst block x{max(d[f'{pol}_c2.5_L10.0_ns_per_ev'] / 2.5 for d in rows):.2f}")
    print('  '.join(line))
