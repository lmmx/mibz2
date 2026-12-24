"""Price RIF (rif3.py counts) against Open's per-visit prices, x1 ms par_fused, m-ratio scaling.

SAVE (map/prices.md s3 + plan.py count weights quoted there):
  chase per removed visit 1.433 ns (chase_or_walk pf); reuse-adjusted: near-reuse removed visits at the 10T chase
  floor 0.933, the rest at c_far = (1.433 - f_all * 0.933) / (1 - f_all) (the stage price is the visit average)
  spelling per removed visit 0.493 * 60.43 ms / m = 1.1214 ns;  per long visit removed 0.267 * 60.43 / 1.707792M
  = 9.448 ns (long visit 9.43 ns 10T, release-prices:43);  bytes unchanged.  Wiring: no credit (all m links wired).
COST per price set (FLOOR / REAL-SIMD / REAL-SCALAR):
  C1 eq/twin bits per row (seq, fused in wiring): 0.02 / 0.10 / 0.282   (R1 cut-orbit table: i9p:4874; cmp32_avx2)
  C2 image-word bit per twin pair (L1 bitmap):    0.252 / 0.40 / 0.67   (pbig_sse2 cat.; fused; mlp_open_l1 i9p:4954)
  unit range set (per selected unit):            0.67 / 1.33 / 1.33    (mlp_open_l1 / _l2 10T, i9p:4954/4961)
  interval-walk event:                           2.85 / 3.7 / 7.9      (P9.3 AVX2 floor; P9.3 all-in est. COND.; P9 floor2)
  walked removed row (seq succ read + F bit):    0.215 / 0.214 / 0.338 (wiring floor 10T; wire_row i9p:5075; wiring pf)
  head link rewrite:                             0.215 / 0.214 / 0.338
  code group (composite code = a sealed band):   5.92 / 9.3 / 11.68    (elim_seal floor 10T; elim_seal_band i9p:5054; pf)
  composite dictionary byte:                     0.017 / 0.095 / 0.095 (word_copy_chunk32_byte i9p:4989; put_byte i9p:5047)
Not priced (labelled risks): spelling slow-down from the larger dictionary, anchor placement, code-space overflow.
usage: python3 price.py rif3_fit.jsonl rif3_held.jsonl
"""
import json
import sys

M1 = 26567581
PRICES = {
    "FLOOR": dict(c1=0.02, c2=0.252, unit=0.67, ev=2.85, row=0.215, head=0.215, grp=5.92, byte=0.017),
    "REAL-SIMD": dict(c1=0.10, c2=0.40, unit=1.33, ev=3.7, row=0.214, head=0.214, grp=9.3, byte=0.095),
    "REAL-SCALAR": dict(c1=0.282, c2=0.67, unit=1.33, ev=7.9, row=0.338, head=0.338, grp=11.68, byte=0.095),
}
CHASE, SPELL, LONG = 1.433, 0.493 * 60.43e6 / M1, 0.267 * 60.43e6 / 1707792
FLOOR_CHASE = 0.933


def price(R, fam, P, reuse=False):
    m = sum(r["m"] for r in R)
    s = M1 / m
    f_all = sum(r["near_all"] for r in R) / m
    c_far = (CHASE - f_all * FLOOR_CHASE) / (1 - f_all)
    F = [r["fam"][fam] for r in R]
    tot = lambda k: sum(f[k] for f in F)
    rem = tot("removed")
    near = tot("near_removed")
    dlong = tot("long_after") - sum(r["base_long"] for r in R)
    chase_save = (near * FLOOR_CHASE + (rem - near) * c_far) if reuse else rem * CHASE
    save = chase_save + rem * SPELL - dlong * LONG
    cost = (m * P["c1"] + sum(r["twins"] for r in R) * P["c2"] + tot("units_sel") * P["unit"] + tot("events") * P["ev"]
            + rem * P["row"] + tot("heads") * P["head"] + tot("groups") * P["grp"] + tot("dict_bytes") * P["byte"])
    return dict(save=save * s / 1e6, cost=cost * s / 1e6, net=(save - cost) * s / 1e6,
                removed_x1=rem * s, events_x1=tot("events") * s, groups_x1=tot("groups") * s,
                dict_kb_per_block=tot("dict_bytes") / len(R) / 1024)


def main(files):
    R = [json.loads(l) for f in files for l in open(f)]
    fams = list(R[0]["fam"].keys())
    print(f"blocks {[r['id'] for r in R]}  m {sum(r['m'] for r in R):,}  x1 scale {M1 / sum(r['m'] for r in R):.3f}")
    print(f"per-visit save: chase {CHASE} + spell {SPELL:.4f}; long visit {LONG:.3f}")
    rows = []
    for fam in fams:
        line = [fam]
        for pn, P in PRICES.items():
            a = price(R, fam, P)
            b = price(R, fam, P, reuse=True)
            line.append(f"{pn}: net {a['net']:+6.2f} (reuse {b['net']:+6.2f}) save {a['save']:5.1f} cost {a['cost']:5.1f}")
            rows.append(dict(fam=fam, prices=pn, **{k: round(v, 3) for k, v in a.items()}, net_reuse=round(b["net"], 3)))
        x = price(R, fam, PRICES["FLOOR"])
        line.append(f"removed {x['removed_x1'] / 1e6:5.2f}M events {x['events_x1'] / 1e6:5.2f}M groups {x['groups_x1'] / 1e6:5.3f}M dict {x['dict_kb_per_block']:6.1f} KiB/blk")
        print(" | ".join(line))
    # per block net at REAL-SIMD / REAL-SCALAR for the best static family
    for fam in ("static6", "static8"):
        for pn in ("REAL-SIMD", "REAL-SCALAR"):
            per = [round(price([r], fam, PRICES[pn], reuse=True)["net"], 1) for r in R]
            print(f"per-block x1-equivalent net, {fam} {pn} (reuse-adjusted): {per}")
    json.dump(rows, open("price.json", "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1:])
