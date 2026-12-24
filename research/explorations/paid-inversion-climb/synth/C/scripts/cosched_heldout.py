"""Held-out-regime check of the co-schedule on the window model (MODEL OUTPUT).

    python3 cosched_cache.py dev 25 && python3 cosched_heldout.py dev 25
dev-b25 has m/n 0.227 (held-out regime 0.2247). Rows: chase alone; all next-block batches fused at
one rate (no spill, 24-uop spill); batches only in the drain quanta. Writes out/cosched_heldout_<blk>.json.
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from cosched_run import LANES, Q, fused_levels, real_selectors, run  # noqa: E402
from cosched_ooo import build  # noqa: E402

tag, idx = sys.argv[1], int(sys.argv[2])
L3 = int(sys.argv[3]) if len(sys.argv) > 3 else 61
lv = np.load(HERE / f"out/cosched_levels_{tag}-b{idx}.npz")
LEVELS, LIVE = lv["levels"], lv["live"]
useful = int(LIVE.sum())
steps = len(LEVELS) // LANES
sel, nsym = real_selectors(tag, idx)
base = run(build(LEVELS, LIVE)[0], L3)["cycles"]
out = dict(block=f"{tag}-b{idx}", L3=L3, useful=useful, executed=len(LEVELS), steps=steps, syms=nsym,
           chase_alone=base, chase_ns_per_useful=base / useful / 4.881, rows=[])
print(json.dumps(out), flush=True)
need = nsym / 2.10 / 4                      # batch-equivalents of the next block (2.10 syms a lookup)
rate = round(need / steps, 3)
for r, drain, spill in ((rate, False, 0), (rate, False, 24), (2.0, True, 0)):
    lv_ch, lut = fused_levels(r, drain, sel, nsym, assoc="fa", blk=(tag, idx))
    P, info = build(lv_ch, LIVE, huff_batches_per_step=r, spill_uops=spill, drain_only=drain, huff_lut_levels=lut)
    nb = info["batches"]
    rf = run(P, L3)
    Ph, _ = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8), huff_batches_per_step=float(nb),
                  chase=False, step_limit=1)
    rh = run(Ph, L3)
    seq = base + rh["cycles"]
    row = dict(rate=r, drain_only=drain, spill=spill, batches=nb, fused=rf["cycles"], huff_alone=rh["cycles"],
               saving_per_batch=(seq - rf["cycles"]) / nb, saving_share_of_chase=(seq - rf["cycles"]) / base,
               saving_share_of_huff=(seq - rf["cycles"]) / rh["cycles"], lut_l1=float((lut == 1).mean()),
               chase_l3=float((lv_ch[LIVE.astype(bool)] == 3).mean()))
    out["rows"].append(row)
    print(json.dumps(row), flush=True)
(HERE / f"out/cosched_heldout_{tag}-b{idx}.json").write_text(json.dumps(out, indent=1))
