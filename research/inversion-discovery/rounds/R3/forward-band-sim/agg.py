"""Aggregate fsim.py `full` outputs: per-block table, pooled ratios, x1 projections (scale by m, by n, by bands)."""
import json
import sys

import numpy as np

X1 = dict(n=209_697_662, m=26_567_581, r=15_141_602, bands=827_858, strips=755_021, steps=2_668_970,
          put_bytes=32_908_218, init_nodes=1_802_974)

rows = []
for fn in sys.argv[1:]:
    for l in open(fn):
        d = json.loads(l); d["_src"] = fn; rows.append(d)

hdr = ("block src m bands=tsv equal steps st/m rigid% super super/m branch br_scan0-1% idx6_0-1% idx6_le2% "
       "chain_sum memo_perf% memo1% long_dist/long fpieces")
print(hdr)
for d in rows:
    br = d["branch_steps"]
    bsh = d["branch_scan_hist_0_1_2_3_4_5_8_9plus"]
    i6 = d["branch_idx6_hist_0_1_2_3plus"]
    print(d["block"], d["_src"].split("_")[1].split(".")[0], d["m"], f'{d["bands"]}={d["tsv_bands"]}', d["cmp"]["equal"],
          d["steps"], round(d["steps"] / d["m"], 3), round(100 * d["steps_rigid"] / d["steps"], 1), d["super_steps"],
          round(d["super_steps"] / d["m"], 3), br, round(100 * (bsh[0] + bsh[1]) / br, 1), round(100 * (i6[0] + i6[1]) / br, 1),
          round(100 * (i6[0] + i6[1] + i6[2]) / br, 2), d["chain_len_sum"],
          round(100 * (1 - d["memo_perfect_steps"] / d["steps"]), 1), round(100 * (1 - d["memo1_executed_steps"] / d["steps"]), 1),
          f'{d["long_distinct"]}/{d["bands_long"]}', d["fpieces"])

def tot(k):
    return sum(d[k] for d in rows)

S = {k: tot(k) for k in ("n", "m", "r", "bands", "steps", "steps_rigid", "super_steps", "branch_steps", "fpieces",
                         "fpieces_strip", "chain_len_sum", "memo_perfect_steps", "memo1_executed_steps", "tsv_steps",
                         "tsv_put_bytes", "tsv_bands", "word_bytes", "long_bytes", "long_distinct_bytes", "bands_long",
                         "long_distinct", "bands_short", "short_distinct", "segments_j0", "components", "tsv_strips",
                         "tsv_long_spells")}
print("\nPOOLED", len(rows), "blocks:", json.dumps(S))
eq = all(d["cmp"]["equal"] for d in rows)
print("all band lists equal Open's:", eq)
print("steps/m %.4f  steps/n %.5f  steps/band %.2f  steps/tsv_steps %.2f  super/m %.4f  super/steps %.3f  branch/steps %.3f"
      % (S["steps"] / S["m"], S["steps"] / S["n"], S["steps"] / S["bands"], S["steps"] / S["tsv_steps"],
         S["super_steps"] / S["m"], S["super_steps"] / S["steps"], S["branch_steps"] / S["steps"]))
# per-block ratio spread
r_sm = np.array([d["steps"] / d["m"] for d in rows]); r_supm = np.array([d["super_steps"] / d["m"] for d in rows])
r_sb = np.array([d["steps"] / d["tsv_bands"] for d in rows])
print("per-block steps/m min %.3f med %.3f max %.3f ; super/m min %.3f med %.3f max %.3f ; steps/band min %.1f max %.1f"
      % (r_sm.min(), np.median(r_sm), r_sm.max(), r_supm.min(), np.median(r_supm), r_supm.max(), r_sb.min(), r_sb.max()))
for unit in ("m", "n", "bands"):
    f = X1[unit] / S[unit if unit != "bands" else "tsv_bands"]
    print(f"x1 by {unit}: steps {S['steps'] * f / 1e6:.2f}M  super {S['super_steps'] * f / 1e6:.2f}M  branch "
          f"{S['branch_steps'] * f / 1e6:.2f}M  fpieces {S['fpieces'] * f / 1e6:.3f}M  word_bytes {S['word_bytes'] * f / 1e6:.2f}M "
          f"segments_j0 {S['segments_j0'] * f / 1e6:.3f}M")
print("fpieces / tsv_strips %.3f ; long distinct/long bands %.3f ; short distinct/short %.3f ; long distinct bytes/long bytes %.3f"
      % (S["fpieces"] / S["tsv_strips"], S["long_distinct"] / S["bands_long"], S["short_distinct"] / S["bands_short"],
         S["long_distinct_bytes"] / S["long_bytes"]))
print("memo perfect saves %.2f%% of steps; single-slot memo saves %.2f%%" %
      (100 * (1 - S["memo_perfect_steps"] / S["steps"]), 100 * (1 - S["memo1_executed_steps"] / S["steps"])))
# branch scan / index pooled
def pool(k):
    return np.sum([d[k] for d in rows], axis=0).tolist()
for k in ("branch_scan_hist_0_1_2_3_4_5_8_9plus", "branch_overlap_hist_2_3_4_5_8_9_16_17plus", "branch_idx4_hist_0_1_2_3plus",
          "branch_idx6_hist_0_1_2_3plus", "branch_idx8_hist_0_1_2_3plus", "superstep_bytes_hist_1_2_3_4_8_9_16_17_32_33plus",
          "scan_hist_0_8_9plus", "bands_per_comp_hist_1_2_3_4_5plus"):
    v = pool(k); t = sum(v)
    print(k, v, [round(100 * x / t, 2) for x in v])
print("chain_len_max", max(d["chain_len_max"] for d in rows), "chain store (sum of chain lengths) bytes total", S["chain_len_sum"],
      "per fpiece %.2f" % (S["chain_len_sum"] / S["fpieces"]))
