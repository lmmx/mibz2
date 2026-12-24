#!/usr/bin/env python3
"""Replay helper: totals of branch_sim.jsonl (guard d < width) -> out/branch_sim_totals.json, and the
exact-guard (d < l) re-run over all 233 parses -> out/branch_sim_guard_overlap.json."""
import json, os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import branch_sim as BS  # noqa: E402
import blocks as B  # noqa: E402
rows = [json.loads(l) for l in open(os.path.join(HERE, 'out', 'branch_sim.jsonl'))]
assert len(rows) == 233
S = {k: sum(r[k] for r in rows) for k in rows[0] if k != 'id'}
json.dump(S, open(os.path.join(HERE, 'out', 'branch_sim_totals.json'), 'w'), indent=1)


def simulate2(ln, d, design, P):
    miss = 0
    widths = {'D1': (16, 32, 64), 'D2': (32, 64), 'D3': (64,)}[design]
    for l, dd in zip(ln, d):
        lit = l == 0
        miss += P.step(1, lit)
        if lit:
            continue
        for k, w in enumerate(widths):
            le = l <= w
            miss += P.step(10 + k, le)
            if le:
                break
        miss += P.step(20, dd < l)
    return miss


tot = dict(D1g=0, D1b=0, D3g=0, charged=0)
for i in B.ids():
    z = np.load(os.path.join(HERE, 'out', f'lz77_b{i:03d}.npz'))
    st, ln, sr = z['st'], z['ln'], z['sr']
    d = np.where(ln > 0, st - sr, 1 << 30)
    lnl, dl = ln.tolist(), d.tolist()
    tot['D1g'] += simulate2(lnl, dl, 'D1', BS.Gshare())
    tot['D1b'] += simulate2(lnl, dl, 'D1', BS.Bimodal())
    tot['D3g'] += simulate2(lnl, dl, 'D3', BS.Gshare())
    tot['charged'] += int((ln > 16).sum())
for k in ('D1g', 'D1b', 'D3g'):
    tot[k + '_excess_ms'] = round((tot[k] - tot['charged']) * 3.65 / 1e6, 3)
json.dump(tot, open(os.path.join(HERE, 'out', 'branch_sim_guard_overlap.json'), 'w'), indent=1)
print(S, tot)
