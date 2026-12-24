"""Terminal-drain time share and the compact drain kernel, with and without Huffman fill (MODEL OUTPUT).

    python3 cosched_drain.py x1 325        # writes out/cosched_drain_<blk>.json
    python3 cosched_drain.py dev 25
Drain quanta: quanta in which some lane is idle for the whole quantum (anchors exhausted). The compact drain
kernel issues hops, tape stores and epilogue only for lanes live in the quantum; Huffman batches of the next
block run only in drain quanta, with 24 spill uops a switch while more than 4 lanes are live and none once
<= 4 are (4 lanes + links base + tape cursor leave 9 GPRs for the batch). Boundaries every 18 batches.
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
L3, BPR = 61, 18
lv = np.load(HERE / f"out/cosched_levels_{tag}-b{idx}.npz")
LEVELS, LIVE = lv["levels"], lv["live"]
useful = int(LIVE.sum())


def phase_split(res):
    marks = res["marks"]
    cyc = [c for _lab, c in marks] + [res["cycles"]]
    drain = sum(cyc[k + 1] - cyc[k] for k, (lab, _c) in enumerate(marks) if lab[0] == "drain")
    nd = sum(1 for lab, _c in marks if lab[0] == "drain")
    return dict(drain_cycles=drain, drain_share=drain / res["cycles"], drain_quanta=nd, quanta=len(marks))


out = dict(block=f"{tag}-b{idx}", L3=L3, useful=useful, rows=[])
P, _ = build(LEVELS, LIVE)
r0 = run(P, L3)
out["shipped"] = dict(cycles=r0["cycles"], ns_per_useful=r0["cycles"] / useful / 4.881, **phase_split(r0))
print(json.dumps(out["shipped"]), flush=True)
P, _ = build(LEVELS, LIVE, compact_drain=True)
r1 = run(P, L3)
out["compact"] = dict(cycles=r1["cycles"], saving_vs_shipped=(r0["cycles"] - r1["cycles"]) / r0["cycles"],
                      **phase_split(r1))
print(json.dumps(out["compact"]), flush=True)
sel, nsym = real_selectors(tag, idx)
for rate in (2.0, 3.0):
    lv_ch, lut = fused_levels(rate, True, sel, nsym, assoc="fa", blk=(tag, idx))
    for compact in (False, True):
        P, info = build(lv_ch, LIVE, huff_batches_per_step=rate, spill_uops=24, drain_only=True,
                        huff_lut_levels=lut, batches_per_run=BPR, compact_drain=compact)
        nb = info["batches"]
        rf = run(P, L3)
        Ph, _ = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8), huff_batches_per_step=float(nb),
                      chase=False, step_limit=1, batches_per_run=BPR)
        rh = run(Ph, L3)
        seq = r0["cycles"] + rh["cycles"]
        row = dict(rate=rate, compact=compact, batches=nb, fused=rf["cycles"], huff_alone=rh["cycles"],
                   saving_cycles=seq - rf["cycles"], saving_share_of_chase=(seq - rf["cycles"]) / r0["cycles"],
                   saving_share_of_huff=(seq - rf["cycles"]) / rh["cycles"],
                   saving_per_batch=(seq - rf["cycles"]) / nb, **phase_split(rf))
        out["rows"].append(row)
        print(json.dumps({k: (round(v, 3) if isinstance(v, float) else v) for k, v in row.items()}), flush=True)
(HERE / f"out/cosched_drain_{tag}-b{idx}.json").write_text(json.dumps(out, indent=1))
