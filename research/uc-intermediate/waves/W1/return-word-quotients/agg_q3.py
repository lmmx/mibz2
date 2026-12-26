"""Aggregate q3_train.jsonl (117 x1 TRAIN blocks)."""
import json, sys
import numpy as np
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else "q3_train.jsonl")]
N = len(rows); assert N in (117, 60), N
S = lambda k: sum(r[k] for r in rows)
m = S("m")
print(f"blocks {N}  m {m:,}  bands {S('bands'):,}  bits17 {sum(r['bits']==17 for r in rows)}  bits18 {sum(r['bits']==18 for r in rows)} bits16 {sum(r['bits']==16 for r in rows)}")
for k in ("edges", "wpairs", "incid", "base_codes", "e_s16", "e_s16_nonll", "w_s16_nonll", "elig_s16", "elig_ll",
          "coh_hops", "fan1"):
    v = np.array([r[k] / r["m"] for r in rows])
    print(f"{k:12s} {S(k):>12,}  {S(k)/m:.4f} m  per-block [{v.min():.4f}, {v.max():.4f}]  mean/blk {S(k)/N:,.0f}")
for k in ("jw_full", "jw_s16", "jw_ll", "jw_fan1"):
    rem = m - S(k)
    v = np.array([1 - r[k] / r["m"] for r in rows])
    print(f"{k:12s} visits {S(k):>12,}  removed {rem:>11,} = {rem/m:.4f}  per-block [{v.min():.4f}, {v.max():.4f}]")
# code-space check: base + pair codes vs stop
for k in ("edges", "e_s16", "e_s16_nonll"):
    over = [r["id"] for r in rows if r["base_codes"] + r[k] > r["stop"]]
    print(f"code space base+{k} > stop: {len(over)} blocks  (max use {max((r['base_codes']+r[k])/r['stop'] for r in rows):.2f} of stop)")
