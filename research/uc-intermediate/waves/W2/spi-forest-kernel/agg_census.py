"""Pool census JSON lines (TRAIN or DEV) and print ratios per r; x1 scale = 26,567,581 / TRAIN Open visits."""
import json, sys
SCALE = 26567581 / 13042101          # W1 interval-maps convention (ratio of Open visits, x1 / TRAIN)
f = sys.argv[1]
rows = [json.loads(l) for l in open(f)]
nb = len(rows)
S = {}
for d in rows:
    for k, v in d.items():
        if isinstance(v, bool) or isinstance(v, str):
            continue
        if isinstance(v, list):
            S[k] = [a + b for a, b in zip(S.get(k, [0] * len(v)), v)]
        else:
            S[k] = S.get(k, 0) + v
r = S["r"]
print(f"{f}: blocks {nb}, exact {sum(d.get('exact', False) for d in rows)}/{nb}")
print(f"  r/blk {r/nb:.0f}  n/blk {S['n']/nb:.0f}  V/blk {S['V']/nb:.0f}  sep runs/blk {S['sep_runs']/nb:.0f}")
for k in ["edges", "single_runs", "deg_ge3", "events", "chain_steps", "chain_runs", "chain_distinct_runs", "split_cells",
          "single_run_cell_steps", "multi_run_cell_steps", "scanned_edges", "wasted_edges", "bsearch_steps", "simd8_loads",
          "trie_nodes", "single_cell_nodes", "nodes_multi_cell", "cells_in_multi_nodes", "final_cells", "pieces", "words"]:
    print(f"  {k:24s} {S[k]/r:8.4f} r   {S[k]/nb:10.1f}/blk   x1 {S[k]*SCALE/1e6:7.3f} M")
print(f"  Lambda KiB/blk {S['Lambda']/nb/1024:.1f}   Lambda x1 {S['Lambda']*SCALE/1e6:.2f} MB   max_stack_cells max {max(d['max_stack_cells'] for d in rows)}")
dh = S["deg_hist"]; tot = sum(dh)
print("  multi-run cell steps by run degree [2, 3-4, 5-8, 9-16, 17-64, >64]:", [round(x / tot, 4) for x in dh])
print(f"  chain steps per chain {S['chain_steps']/S['chain_runs']:.3f}; chain steps per distinct chain run {S['chain_steps']/S['chain_distinct_runs']:.3f}")
print(f"  jump-compression accesses (distinct runs + jumps) / chain steps = {(S['chain_distinct_runs']+S['chain_runs'])/S['chain_steps']:.3f}")
mn = min(rows, key=lambda d: d['events']/d['r']); mx = max(rows, key=lambda d: d['events']/d['r'])
print(f"  events/r per block: min {mn['events']/mn['r']:.3f} (id {mn['id']}), max {mx['events']/mx['r']:.3f} (id {mx['id']})")
