#!/usr/bin/env python3
"""Aggregate chains_*.jsonl and layout.jsonl: per-block and pooled (run-weighted) tables.
usage: python3 agg.py > agg.out"""
import glob
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

D = "/home/user/mibz2/research/inversion-discovery/rounds/R8/intra-block-chains/"
rows = []
for f in sorted(glob.glob(D + "chains_*.jsonl")):
    for l in open(f):
        d = json.loads(l)
        if "config" in d:
            rows.append(d)
lay = [json.loads(l) for l in open(D + "layout.jsonl")]
fit, held = B.split()

print("## layout (bytes per run; 16-B lines; psi identity asserted on every row)")
print("| block | split | r | F4 B/run | F4 KiB | F4 slots | F4b B/run | F5 B/run | F3 B/run | abs8 KiB | sub-pieces/r F4 |")
print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
for d in lay:
    sp = "fit" if d["block"] in fit else "held"
    print(f"| {d['block']} | {sp} | {d['r']} | {d['F4']['B_per_run']:.3f} | {d['F4']['KiB']:.1f} | {d['F4']['slots_mean']:.3f} | "
          f"{d['F4b']['B_per_run']:.3f} | {d['F5']['B_per_run']:.3f} | {d['F3']['B_per_run']:.3f} | {d['abs8_KiB']:.1f} | "
          f"{d['F4']['sub']/d['r']:.4f} |")
R = sum(d["r"] for d in lay)
for f in ("F4", "F4b", "F5", "F3"):
    print(f"pooled {f}: {16*sum(d[f]['lines'] for d in lay)/R:.3f} B/run")
print()

cfgs = ["seq", "M1C8", "M1C16", "M2C16K128", "M2C8K512", "M2C16K1024"]
keys = ["z_ratio_i", "z_ratio_ii", "cross_src_i", "later_src_i", "loads_min_mean", "loads_interp_mean",
        "loads_tier2_mean", "loads_interp_minside", "loads_interp_blind", "loads_interp_maxside", "loads_max_mean", "gt1_min", "interp_gt1", "far_share", "miss_256k", "miss_192k",
        "miss_128k", "miss_interp_256k", "n1ref_miss_256k", "event_eff", "byte_eff"]
print("## per block x config")
for c in cfgs:
    print(f"### {c}")
    print("| block | r | KiB | " + " | ".join(keys) + " |")
    print("|---|---:|---:|" + "---:|" * len(keys))
    for d in rows:
        if d["config"] != c:
            continue
        vals = [d.get(k, float("nan")) for k in keys]
        print(f"| {d['block']} | {d['r']} | {d['table_KiB']:.0f} | " + " | ".join(f"{v:.4f}" for v in vals) + " |")
    sel = [d for d in rows if d["config"] == c]
    w = np.array([d["events"] for d in sel], float)
    pooled = {}
    for k in keys:
        v = np.array([d.get(k, np.nan) for d in sel], float)
        pooled[k] = float(np.nansum(v * w) / w[~np.isnan(v)].sum()) if (~np.isnan(v)).any() else float("nan")
    zr = sum(d["z_i"] for d in sel) / sum(d["z_i"] for d in rows if d["config"] == "seq")
    zr2 = float("nan")
    print(f"pooled (event-weighted): " + ", ".join(f"{k} {v:.4f}" for k, v in pooled.items()))
    print(f"pooled z ratio (i) {zr:.4f}, (ii) {zr2:.4f}; events/r {sum(d['events'] for d in sel)/sum(d['r'] for d in sel):.5f}")
    # consumer deltas (per-block ms, x1-scaled later): copy loop and source gather vs seq
    dk = sum(d["Kcopy_ms_i"] for d in sel) - sum(d["Kcopy_ms_i"] for d in rows if d["config"] == "seq")
    ds = sum(d["Ksrc_ms_i"] for d in sel) - sum(d["Ksrc_ms_i"] for d in rows if d["config"] == "seq")
    base = sum(d["Kcopy_ms_i"] + d["Ksrc_ms_i"] for d in rows if d["config"] == "seq")
    print(f"consumer delta (i) over {len(sel)} blocks: copy {dk*1e3:.1f} us, source {ds*1e3:.1f} us, relative to seq copy+src {base*1e3:.1f} us -> {(dk+ds)/base:+.4f}")
    s2 = [d for d in sel if "Kcopy_ms_ii" in d]
    if s2:
        bl = {d["block"] for d in s2}
        sq = [d for d in rows if d["config"] == "seq" and d["block"] in bl]
        dk2 = sum(d["Kcopy_ms_ii"] for d in s2) - sum(d["Kcopy_ms_i"] for d in sq)
        ds2 = sum(d["Ksrc_ms_ii"] for d in s2) - sum(d["Ksrc_ms_i"] for d in sq)
        b2 = sum(d["Kcopy_ms_i"] + d["Ksrc_ms_i"] for d in sq)
        print(f"consumer delta (ii) over {len(s2)} blocks: copy {dk2*1e3:.1f} us, source {ds2*1e3:.1f} us -> {(dk2+ds2)/b2:+.4f}; "
              f"z ratio (ii) {sum(d['z_ii'] for d in s2)/sum(d['z_i'] for d in sq):.4f}")
    print()

print("## histograms pooled (M2C16K1024 and seq): line distance min side / interp error / tier2 error / piece distance")
for c in ("seq", "M2C16K1024"):
    sel = [d for d in rows if d["config"] == c]
    for k in ("dline_min_hist", "dline_max_hist", "interp_err_hist", "tier2_err_hist", "dpiece_min_hist"):
        h = np.sum([d[k] for d in sel], axis=0)
        print(c, k, (h / h.sum()).round(4).tolist())
