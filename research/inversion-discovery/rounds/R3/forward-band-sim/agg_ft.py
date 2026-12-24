"""Aggregate ftower.py outputs (ft40.jsonl) and compare with Open's elimination steps (kern40.jsonl, tsv_steps).
usage: python3 agg_ft.py ft40.jsonl kern40.jsonl"""
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
kn = {d['block']: d for d in map(json.loads, open(sys.argv[2]))}
S = lambda k: sum(d[k] for d in rows)
X_STEPS, X_OPEN, X_M = 11244755, 2668970, 26567581
print('blocks', len(rows), sorted(d['block'] for d in rows))
print('all equal Open:', all(d['equal_open'] for d in rows), ' bands', S('bands'), ' m', S('m'))
st, ss, it, ev = S('serial_steps'), S('serial_super'), S('interval_steps'), S('events')
O = sum(kn[d['block']]['tsv_steps'] for d in rows)
print(f'serial steps {st}  serial super-steps {ss}  tower interval steps {it} ({it/st:.4f} of steps)  tower events {ev} '
      f'({ev/ss:.4f} of super, {ev/st:.4f} of steps, {ev/O:.4f} of Open elimination steps {O})')
print(f"splits {S('splits')}  extra children {S('extra_children')}  non-literal bands {S('bands')-S('lit_bands')}  literal bands {S('lit_bands')}  non-literal segments {S('nonlit_segments')}")
print(f'x1: interval steps {X_STEPS*it/st/1e6:.3f}M  events {X_STEPS*ev/st/1e6:.3f}M (via Open steps {X_OPEN*ev/O/1e6:.3f}M, via m {X_M*ev/S("m")/1e6:.3f}M)  '
      f'splits {X_STEPS*S("splits")/st/1e6:.3f}M  extra children {X_STEPS*S("extra_children")/st/1e6:.3f}M')
r = [d['events'] / kn[d['block']]['tsv_steps'] for d in rows]
print(f'per-block events/Open steps min {min(r):.3f} max {max(r):.3f}; max depth {max(d["max_depth"] for d in rows)}; longest segment events {max(d["longest_segment_events"] for d in rows)}')
