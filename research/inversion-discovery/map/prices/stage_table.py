#!/usr/bin/env python3
"""Dump the 0.5.35 cost-map stage table (ns/unit, unit, weights, x1 ms) per route.
Read-only use of research/cost-map/plan.py; no build. Run from anywhere."""
import sys, json, pathlib
ROOT = pathlib.Path('/home/user/mibz2')
sys.path.insert(0, str(ROOT / 'research/cost-map'))
from plan import CostPlanner, IdeaSpec  # noqa
P = CostPlanner(release='0.5.35')
out = {}
for mode in ('1t', '10t_par_fused', '10t_direct', '10t_stream'):
    try:
        tbl = P._base_stage_table(mode)
        pred = P.predict(IdeaSpec(name='null'), mode)
    except Exception as e:  # noqa
        print(mode, 'ERR', e); continue
    rows = []
    for st, info in tbl.items():
        u = info.get('unit_key'); ns = info.get('ns')
        c1 = P.c1.get(u, float('nan'))
        ms_x1 = pred['stages'][st]['base_ms'] / 4 if st in pred['stages'] else float('nan')
        rows.append((st, u, ns, info.get('ns_lo'), info.get('ns_hi'), c1, ms_x1, info.get('weights'), info.get('role')))
    print(f'== {mode}  wall_ms_x4={pred.get("base_wall_ms", pred.get("wall_ms"))}  keys={sorted(k for k in pred if not isinstance(pred[k], dict))[:12]}')
    tot = 0
    for st, u, ns, lo, hi, c1, ms, w, role in rows:
        tot += ms if ms == ms else 0
        print(f'  {st:16} unit={u:14} ns={ns:8.4f} [{(lo or 0):.4f},{(hi or 0):.4f}] count_x1={c1:14,.0f} x1_ms={ms:8.3f} role={role} w={w}')
    print(f'  sum x1 ms = {tot:.3f}')
    out[mode] = rows
