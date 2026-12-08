#!/usr/bin/env python3
"""Recompute the v5h record's held-out medians and ratios from its raw per-repeat TSVs.

Cells: {baseline,native} x {WARM,EVICT64}. Reports median c_cpu_ms per arm, C/v4d, C/v2,
CE/ctrl4, control spread (max/min of ctrl4 ce_cpu_ms) and v5h-vs-v4d repeat overlap.
"""

import csv, json, pathlib, statistics as st, sys

REPO = pathlib.Path(__file__).resolve().parents[3]
D = REPO / "research/permutation-constructor-probes/top3gram-multisentinel-induction/data"
out = {}
for build in ("baseline", "native"):
    rows = list(csv.DictReader(open(D / f"heldout_{build}.tsv"), delimiter="\t"))
    for mode in sorted({r["mode"] for r in rows}):
        by = {}
        for r in rows:
            if r["mode"] == mode:
                by.setdefault(r["arm"], []).append(r)
        med = lambda a, k: st.median(float(r[k]) for r in by[a])
        c = {a: med(a, "c_cpu_ms") for a in by}
        ce = {a: med(a, "ce_cpu_ms") for a in by}
        ctrl = [float(r["ce_cpu_ms"]) for r in by["ctrl_open_fwd_4lane"]]
        v5h = [float(r["c_cpu_ms"]) for r in by["v5h_fused_surgical"]]
        v4d = [float(r["c_cpu_ms"]) for r in by["v4d_endpoint_direct7"]]
        cell = dict(
            repeats=len(v5h),
            ctrl_spread=round(max(ctrl) / min(ctrl), 4),
            v5h_c=round(c["v5h_fused_surgical"], 2),
            v5h_ce=round(ce["v5h_fused_surgical"], 2),
            ctrl4_ce=round(ce["ctrl_open_fwd_4lane"], 2),
            v5h_over_v4d=round(c["v5h_fused_surgical"] / c["v4d_endpoint_direct7"], 4),
            v5h_over_v2=round(c["v5h_fused_surgical"] / c["v2_back_trie_mlp4"], 4),
            ce_over_ctrl4=round(ce["v5h_fused_surgical"] / ce["ctrl_open_fwd_4lane"], 4),
            zero_overlap_vs_v4d=max(v5h) < min(v4d),
            pk_avg_kib=round(med("v5h_fused_surgical", "pk_avg_kib"), 1),
        )
        out[f"{build}_{mode}"] = cell
        print(build, mode, cell)
(pathlib.Path(__file__).parent / "recompute.json").write_text(
    json.dumps(out, indent=1, sort_keys=True) + "\n"
)
