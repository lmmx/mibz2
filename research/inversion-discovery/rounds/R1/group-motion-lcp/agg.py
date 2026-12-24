"""aggregate gm.py JSONL: sums over blocks and the decisive ratios.  python3 agg.py FILE.jsonl"""
import json
import sys

rows = [json.loads(s) for s in open(sys.argv[1])]
ids = [r["id"] for r in rows]
tot = {k: sum(r[k] for r in rows) for k in ("n", "r", "m", "z")}
laws = {k: sum(r["laws"][k] for r in rows) for k in rows[0]["laws"]}
print(f"blocks {len(rows)} ids {ids}")
print("totals", tot)
print("law checks (summed):", laws)
keys = ["phrases", "bytes", "groups", "members_total", "sum_l_groups", "sum_kl_groups", "PS", "PS_postbreak",
        "PS_band", "vis_members", "rigid_sum", "vis_served", "twin_bytes", "vis_twin", "PS_served",
        "PS_band_served", "src_rigid_bytes", "vis_src_rigid", "src_in_group", "dist1_phrases", "start_retained",
        "groups_served1"]
for L0 in (16, 64, 256):
    s = {k: sum(r[f"L{L0}"][k] for r in rows) for k in keys}
    kmax = max(r[f"L{L0}"]["k_max"] for r in rows)
    kh = {}
    for r in rows:
        for a, v in r[f"L{L0}"]["k_hist_groups"].items():
            kh[a] = kh.get(a, 0) + v
    rh = [sum(r[f"L{L0}"]["rigid_frac_hist"][j] for r in rows) for j in range(6)]
    print(f"\n== copy phrases >= {L0} B ==")
    for k in keys:
        print(f"  {k:16s} {s[k]:>14,}")
    print(f"  k_max {kmax}; k histogram over groups {kh}")
    print(f"  rigid fraction histogram over groups [0,.1,.25,.5,.75,.9,1]: {rh}")
    m = tot["m"]
    n = tot["n"]
    print(f"  bytes share of n                    {s['bytes']/n:.4f}")
    print(f"  visits inside served phrases / m    {s['vis_served']/m:.4f}")
    print(f"  sharing factor phrases/groups       {s['phrases']/s['groups']:.3f}; groups serving 1 phrase {s['groups_served1']/s['groups']:.3f}")
    print(f"  mean group size k (members/groups)  {s['members_total']/s['groups']:.2f}")
    print(f"  rigid share of group depth (bytes)  {s['rigid_sum']/s['sum_l_groups']:.4f}")
    print(f"  psi-level PS per served byte        {s['PS']/s['bytes']:.3f}  (rigid part {s['sum_l_groups']/s['bytes']:.3f}, post-break {s['PS_postbreak']/s['bytes']:.3f})")
    print(f"  psi-level PS_served per served byte {s['PS_served']/s['bytes']:.3f}")
    print(f"  band-level PS_band / vis_served     {s['PS_band']/s['vis_served']:.3f}  (full-group monotone resume)")
    print(f"  band-level PS_band / vis_members    {s['PS_band']/s['vis_members']:.3f}  (if every member were served)")
    print(f"  PS_band_served / vis_served         {s['PS_band_served']/s['vis_served']:.4f}  (served-only pruning)")
    print(f"  saved by sharing (vis_served - PS_band_served - jumps) / m  {(s['vis_served']-s['PS_band_served']-s['phrases'])/m:.4f}")
    print(f"  source-rigid visits / vis_served    {s['vis_src_rigid']/s['vis_served']:.4f}  bytes {s['src_rigid_bytes']/s['bytes']:.4f}")
    print(f"  best-twin visits / vis_served       {s['vis_twin']/s['vis_served']:.4f}  bytes {s['twin_bytes']/s['bytes']:.4f}")
    print(f"  phrase start retained               {s['start_retained']/s['phrases']:.4f}")
