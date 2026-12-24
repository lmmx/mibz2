"""Run boundaries, spill and switch granularity on the window model (MODEL OUTPUT).

    python3 cosched_bound.py            # writes out/cosched_bound.json
x1-b325 at the calibrated L3 (61 cycles: chase alone 5.36 cycles a useful hop = 1.10 ns). One boundary block
(mispredicted exit, 16 single-symbol lookups on the r15 chain, next-run set-up; about 125 cycles alone) every
18 batches (x1-b325: 11,491 batches over 626 runs). Huffman alone carries the same boundaries.
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from cosched_run import LEVELS, LIVE, LANES, Q, fused_levels, real_selectors, run  # noqa: E402
from cosched_ooo import build  # noqa: E402

L3, RATE, BPR, BL = 61, 0.9, 18, 16
sel, nsym = real_selectors()
base = run(build(LEVELS, LIVE)[0], L3)["cycles"]
lv_ch, lut = fused_levels(RATE, False, sel, nsym, assoc="fa")
rows = []
for spill, group in ((0, 1), (24, 1), (48, 1), (48, 2), (24, 2)):
    P, info = build(lv_ch, LIVE, huff_batches_per_step=RATE, spill_uops=spill, huff_lut_levels=lut,
                    batches_per_run=BPR, boundary_lookups=BL, group=group)
    nb = info["batches"]
    rf = run(P, L3)
    Ph, _ = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8), huff_batches_per_step=float(nb),
                  chase=False, step_limit=1, batches_per_run=BPR, boundary_lookups=BL)
    rh = run(Ph, L3)
    seq = base + rh["cycles"]
    row = dict(L3=L3, rate=RATE, spill_per_switch=spill, group=group, spill_per_batch=spill / group, batches=nb,
               runs=nb // BPR, chase_alone=base, huff_alone=rh["cycles"], fused=rf["cycles"],
               saving_cycles=seq - rf["cycles"], saving_per_batch=(seq - rf["cycles"]) / nb,
               saving_share_of_huff=(seq - rf["cycles"]) / rh["cycles"],
               saving_share_of_chase=(seq - rf["cycles"]) / base, flushes=rf["flushes"])
    rows.append(row)
    print(json.dumps({k: (round(v, 3) if isinstance(v, float) else v) for k, v in row.items()}), flush=True)
(HERE / "out/cosched_bound.json").write_text(json.dumps(rows, indent=1))
