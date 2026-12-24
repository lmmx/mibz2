"""Saturation and latency sensitivity of the full co-schedule on the window model (MODEL OUTPUT).

    python3 cosched_sweep.py            # writes out/cosched_sweep.json
Rows: (L3 latency, batches a step, spill uops a switch) -> saving per batch and share of the chase.
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from cosched_run import LEVELS, LIVE, LANES, Q, fused_levels, real_selectors, run  # noqa: E402
from cosched_ooo import build  # noqa: E402

sel, nsym = real_selectors()
rows = []
cases = [(61, 2.0, 0), (61, 2.0, 12), (61, 3.0, 0), (61, 0.9, 12), (90, 0.9, 0), (90, 0.9, 24), (90, 1.8, 0),
         (50, 0.9, 0), (50, 0.9, 24)]
base = {}
for l3, rate, spill in cases:
    if l3 not in base:
        base[l3] = run(build(LEVELS, LIVE)[0], l3)["cycles"]
    lv_ch, lut = fused_levels(rate, False, sel, nsym, assoc="fa")
    P, info = build(lv_ch, LIVE, huff_batches_per_step=rate, spill_uops=spill, huff_lut_levels=lut)
    nb = info["batches"]
    rf = run(P, l3)
    Ph, _ = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8), huff_batches_per_step=float(nb),
                  chase=False, step_limit=1)
    rh = run(Ph, l3)
    seq = base[l3] + rh["cycles"]
    row = dict(L3=l3, rate=rate, spill=spill, batches=nb, chase_alone=base[l3], fused=rf["cycles"],
               huff_alone=rh["cycles"], saving_per_batch=(seq - rf["cycles"]) / nb,
               saving_share_of_chase=(seq - rf["cycles"]) / base[l3],
               chase_ns_per_useful=base[l3] / int(LIVE.sum()) / 4.881)
    rows.append(row)
    print(json.dumps({k: (round(v, 3) if isinstance(v, float) else v) for k, v in row.items()}), flush=True)
(HERE / "out/cosched_sweep.json").write_text(json.dumps(rows, indent=1))
