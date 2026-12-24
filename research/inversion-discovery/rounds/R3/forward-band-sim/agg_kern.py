"""Aggregate kernel counts (fsim.py kern) over blocks; ratio-project to x1 using exact x1 totals:
sum(w_B-1) = 11,244,755 (R2 cut-orbit-bands all-233 census, equal to P8's step definition), bands 827,858,
strips 755,021, m 26,567,581, n 209,697,662."""
import json, sys
import numpy as np
X1 = dict(steps=11_244_755, bands=827_858, strips=755_021, m=26_567_581, n=209_697_662)
rows = [json.loads(l) for fn in sys.argv[1:] for l in open(fn)]
tot = lambda k: sum(d[k] for d in rows)
print("blocks", len(rows), "all bands == tsv:", all(d["bands_eq_tsv"] for d in rows))
S = {k: tot(k) for k in ("n", "m", "bands", "steps", "steps_rigid", "super_steps", "super_branch", "super_endR_rigid",
                         "fragments", "frag_rigid", "fpieces", "fpieces_R", "segments", "segments_literal", "bands_lit",
                         "bands_nonlit", "ss_bytes_le16", "ss_bytes_gt16", "word_bytes", "tsv_steps", "tsv_strips", "tsv_put_bytes")}
print(json.dumps(S))
f_steps = X1["steps"] / S["steps"]; f_str = X1["strips"] / S["tsv_strips"]; f_b = X1["bands"] / S["bands"]
print("ratio to steps: super %.4f branch %.4f rigid %.4f" % (S["super_steps"] / S["steps"], S["super_branch"] / S["steps"], S["steps_rigid"] / S["steps"]))
print("x1 (ratio to exact steps): super-steps %.3fM, branching scans %.3fM, endR-rigid %.3fM" %
      (S["super_steps"] * f_steps / 1e6, S["super_branch"] * f_steps / 1e6, S["super_endR_rigid"] * f_steps / 1e6))
print("x1 (ratio to strips): fragments %.3fM rigid frags %.3fM (%.1f%%) fpieces %.3fM (R blocks %.3fM) segments %.3fM (literal %.3fM)" %
      (S["fragments"] * f_str / 1e6, S["frag_rigid"] * f_str / 1e6, 100 * S["frag_rigid"] / S["fragments"], S["fpieces"] * f_str / 1e6,
       S["fpieces_R"] * f_str / 1e6, S["segments"] * f_str / 1e6, S["segments_literal"] * f_str / 1e6))
print("x1 (ratio to bands): literal bands %.3fM, non-literal %.3fM" % (S["bands_lit"] * f_b / 1e6, S["bands_nonlit"] * f_b / 1e6))
print("per-block super/steps min %.3f max %.3f; super/m min %.3f med %.3f max %.3f" % (
    min(d["super_steps"] / d["steps"] for d in rows), max(d["super_steps"] / d["steps"] for d in rows),
    min(d["super_steps"] / d["m"] for d in rows), float(np.median([d["super_steps"] / d["m"] for d in rows])),
    max(d["super_steps"] / d["m"] for d in rows)))
for k in (6, 7, 8, 9):
    h = np.sum([d[f"bidx{k}_hist_0_15_16plus"] for d in rows], axis=0); t = h.sum()
    ge8 = h[8:].sum(); ge16 = h[16]
    print(f"idx{k} ({rows[0][f'idx{k}_entries']} entries/block): scan 0 {100*h[0]/t:.2f}%  1 {100*h[1]/t:.2f}%  2 {100*h[2]/t:.2f}%  3-7 {100*h[3:8].sum()/t:.2f}%  >=8 {100*ge8/t:.3f}%  >=16 {100*ge16/t:.4f}%")
print("super-step emitted bytes <=16: %.4f%%, max %d" % (100 * S["ss_bytes_le16"] / (S["ss_bytes_le16"] + S["ss_bytes_gt16"]), max(d["ss_bytes_max"] for d in rows)))
h = np.sum([d["nonlit_seg_bands_hist_1_2_3_4plus"] for d in rows], axis=0)
print("non-literal segments by bands inside (1,2,3,4+):", h.tolist(), "segments literal share %.3f" % (S["segments_literal"] / S["segments"]))
print("max fpieces per block", max(d["fpieces"] for d in rows), "u16 ok", all(d["max_fpieces_u16"] for d in rows))
print("super per non-literal band mean %.2f, max per band %d" % (np.mean([d["super_per_nonlit_band_mean"] for d in rows]), max(d["super_per_band_max"] for d in rows)))
