#!/usr/bin/env python3
"""Per-block spread of the decisive ratios on the 16 fresh blocks (fresh8.jsonl, fresh8b.jsonl) -> stability.txt."""
import json, statistics as S, sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B
fit, held = B.split()
rows = [json.loads(l) for f in ['fresh8.jsonl', 'fresh8b.jsonl'] for l in open(f)]
ids = [d['id'] for d in rows]
print("blocks:", ids)
print("held-out:", [i for i in ids if i in set(held)], " fit:", [i for i in ids if i in set(fit)])
def rng(name, f, rs=rows):
    v = [f(d) for d in rs]
    print(f"{name:40s} min {min(v):.3f}  median {S.median(v):.3f}  max {max(v):.3f}")
rng("fwd_walk_searches / open_steps", lambda d: d['fwd_walk_searches'] / d['open_steps'])
rng("fwd_searches(+R-blocks) / open_steps", lambda d: d['fwd_searches'] / d['open_steps'])
rng("fwd_events / open_steps", lambda d: d['fwd_events'] / d['open_steps'])
rng("fwd_pieces / pieces (bwd)", lambda d: d['fwd_pieces'] / d['pieces'])
rng("fwd_events / bwd_events", lambda d: d['fwd_events'] / d['bwd_events'])
rng("fwd_floors / band_floors (P8)", lambda d: d['fwd_floors'] / d['band_floors'])
rng("scalar exits / bands", lambda d: (d['lane_band_exits'] + d['fwd_walk_multi']) / d['bands'])
rng("literal bands / bands", lambda d: d['bands_literal'] / d['bands'])
rng("pieces (bwd tower) / band_floors", lambda d: d['pieces'] / d['band_floors'])
rng("content_nodes / band_floors", lambda d: d['content_nodes'] / d['band_floors'])
rng("content_intervals / pieces", lambda d: d['content_intervals'] / d['pieces'])
rng("content_intervals_I / pieces", lambda d: d['content_intervals_I'] / d['pieces'])
rng("fwd_sync_intervals / fwd_floors", lambda d: d['fwd_sync_intervals'] / d['fwd_floors'])
r8 = [d for d in rows if 'sa_rows_total' in d]
rng("SA(u) rows / Z_u rows (8 blocks)", lambda d: d['sa_rows_total'] / d['z_rows_total'], r8)
rng("nodes with Z_u = SA(u) (8 blocks)", lambda d: d['sa_exact_nodes'] / d['sa_nodes'], r8)
