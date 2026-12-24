"""RIF pricing v2 (supersedes price.py's cost model; price.py kept as the first draft).

Construction model (after Open's wiring, before the chase; removed rows keep their link slots, no renumbering):
 1 twin/eq scan over links: tw[a] <=> link[a+1] == link[a] + 1 (same code, next + 1), one 32-bit run scan;
   priced per twin piece (m - twins) at cmp32_avx2 0.282 ns/run (i9 catalogue, map/prices.md s5) [METHOD],
   0.02 ns/row fused into wiring [FLOOR allowance]
 2 per selected twin run (width >= Wmin): one random L1/L2 access to the eq/Y bitmaps at its image, set Y bits:
   rand_hop_mlp_open_l2 1.33 (i9p:4961) [METHOD], _l1 0.67 (i9p:4954) [FLOOR]
 3 interval walk: events x EV (swept), removed rows walked x wire_row 0.214 (i9p:5075) [METHOD] / wiring floor
   0.215 [FLOOR]; head link rewrite x 0.214 / 0.215
 4 composite dictionary: inline groups put_inline_le16 5.55, long groups put_cold_gt16 13.8 + put_byte 0.095/B
   (i9p:5033-5047) [METHOD]; FLOOR: seal floor 5.92 per group (i9f) + word_copy_chunk32_byte 0.017/B (i9p:4989)
SAVE per removed visit: stage (stale, ranks only): chase 1.433 + spell 0.493*60.43ms/m = 1.121; reuse-adjusted
chase (near-reuse removed visits at the 0.933 10T floor); per long visit removed 0.267*60.43ms/long_spells = 9.448.
Floor-consistent SAVE: chase floor 0.933 + spelling floor 0.830 per visit (R1: m x 1.763 = 46.83 ms), long 9.43.
EV sweep: 2.85 (P9.3 exact AVX2 floor kernel, L1/L2 tables), 3.77 (2.85 x P9.3 full-kernel factor 45/34),
4.45 (rand_hop_mlp_open_l3 > 256 KiB, i9p:4968: RIF walks links, m x 4 B >= 340 KiB/block), 7.9 (P9 scalar
floor2), 10.86 (Open elimination step 10T, i9f:162).
usage: python3 price2.py rif3_fit.jsonl rif3_held.jsonl
"""
import csv
import json
import math
import sys

M1 = 26567581
BAR = 8.052
CHASE, FLOOR_CHASE = 1.433, 0.933
SPELL = 0.493 * 60.43e6 / M1
LONG = 0.267 * 60.43e6 / 1707792
FLOOR_SPELL, FLOOR_LONG = 0.830, 9.43
EVS = (2.85, 3.77, 4.45, 7.9, 10.86)


def tot(F, k):
    return sum(f[k] for f in F)


def fam_counts(R, fam):
    F = [r["fam"][fam] for r in R]
    w = fam.lstrip("static").lstrip("adapt")
    runs_sel = sum(r["twin_runs"][w][0] for r in R)
    c = dict(m=sum(r["m"] for r in R), twins=sum(r["twins"] for r in R), runs_sel=runs_sel,
             removed=tot(F, "removed"), near=tot(F, "near_removed"), events=tot(F, "events"), heads=tot(F, "heads"),
             groups=tot(F, "groups"), groups_long=tot(F, "groups_long"), dict_bytes=tot(F, "dict_bytes"),
             dlong=tot(F, "long_after") - sum(r["base_long"] for r in R), near_all=sum(r["near_all"] for r in R))
    c["long_bytes"] = c["dict_bytes"] - 16 * (c["groups"] - c["groups_long"])
    return c


def price(c, tier):
    s = M1 / c["m"]
    f_all = c["near_all"] / c["m"]
    c_far = (CHASE - f_all * FLOOR_CHASE) / (1 - f_all)
    rem = c["removed"]
    save_stage = rem * (CHASE + SPELL) - c["dlong"] * LONG
    save_reuse = c["near"] * FLOOR_CHASE + (rem - c["near"]) * c_far + rem * SPELL - c["dlong"] * LONG
    save_floor = rem * (FLOOR_CHASE + FLOOR_SPELL) - c["dlong"] * FLOOR_LONG
    if tier in ("METHOD", "METHOD_C1F"):
        c1 = (c["m"] - c["twins"]) * 0.282 if tier == "METHOD" else c["m"] * 0.05
        fixed = (c1 + c["runs_sel"] * 1.33 + rem * 0.214 + c["heads"] * 0.214
                 + (c["groups"] - c["groups_long"]) * 5.55 + c["groups_long"] * 13.8 + c["long_bytes"] * 0.095)
    else:
        fixed = (c["m"] * 0.02 + c["runs_sel"] * 0.67 + rem * 0.215 + c["heads"] * 0.215 + c["groups"] * 5.92
                 + c["dict_bytes"] * 0.017)
    out = dict(save_stage=save_stage * s / 1e6, save_reuse=save_reuse * s / 1e6, save_floor=save_floor * s / 1e6,
               fixed=fixed * s / 1e6, events_x1=c["events"] * s)
    for ev in EVS:
        out[f"net_reuse@{ev}"] = (save_reuse - fixed - c["events"] * ev) * s / 1e6
    ev0 = (save_reuse - fixed) / max(1, c["events"])
    evbar = (save_reuse - fixed - BAR * 1e6 / s) / max(1, c["events"])
    out["ev_breakeven_0"], out["ev_breakeven_bar"] = ev0, evbar
    out["net_floor_consistent@2.85"] = (save_floor - fixed - c["events"] * 2.85) * s / 1e6
    return out


def code_space(R, fam, costs):
    worst = []
    for r in R:
        row = costs[str(r["id"])]
        m = r["m"]
        bits = math.ceil(math.log2(m))
        codes = 256 + int(row["bands_short"]) + int(row["bands_long"]) + r["fam"][fam]["groups"]
        worst.append((codes / 2 ** (31 - bits), r["id"], codes, bits))
    return max(worst)


def main(files):
    R = [json.loads(l) for f in files for l in open(f)]
    costs = {row["block"]: row for row in csv.DictReader(open(
        "/home/user/mibz2/research/cost-map/results/block-costs.tsv"), delimiter="\t")}
    assert all(int(costs[str(r["id"])]["m"]) == r["m"] for r in R), "m mismatch with block-costs.tsv"
    dl = [(r["id"], r["base_long"] - int(costs[str(r["id"])]["long_spells"])) for r in R]
    assert all(abs(d) <= 0.005 * r["base_long"] for (_, d), r in zip(dl, R)), dl
    print("long visits: capture minus block-costs.tsv long_spells per block:", dl)
    print(f"blocks {[r['id'] for r in R]} m {sum(r['m'] for r in R):,} scale {M1 / sum(r['m'] for r in R):.3f}"
          f"  (m matches block-costs.tsv)")
    rows = []
    for fam in R[0]["fam"]:
        c = fam_counts(R, fam)
        s = M1 / c["m"]
        P = price(c, "METHOD")
        Q = price(c, "FLOOR")
        F1 = price(c, "METHOD_C1F")
        cs = code_space(R, fam, costs)
        print(f"{fam:8s} rem {c['removed'] * s / 1e6:5.2f}M ev {c['events'] * s / 1e6:5.2f}M runs {c['runs_sel'] * s / 1e6:4.2f}M "
              f"grp {c['groups'] * s / 1e6:5.3f}M dict {c['dict_bytes'] / len(R) / 1024:5.1f}KiB | save st {P['save_stage']:5.1f} "
              f"reuse {P['save_reuse']:5.1f} floor {P['save_floor']:5.1f} | METHOD fixed {P['fixed']:5.1f} net@ev "
              + " ".join(f"{P[f'net_reuse@{e}']:+6.1f}" for e in EVS)
              + f" | ev*(0) {P['ev_breakeven_0']:5.2f} ev*(bar) {P['ev_breakeven_bar']:5.2f} | FLOOR fixed {Q['fixed']:4.1f} "
              f"net@2.85 {Q['net_reuse@2.85']:+5.1f} ev*(bar) {Q['ev_breakeven_bar']:5.2f} floor-consistent {Q['net_floor_consistent@2.85']:+5.1f}"
              f" | C1-fused METHOD net@ev " + " ".join(f"{F1[f'net_reuse@{e}']:+5.1f}" for e in EVS)
              + f" ev*(bar) {F1['ev_breakeven_bar']:5.2f} | codes/limit max {cs[0]:.2f} (blk {cs[1]})")
        rows.append(dict(fam=fam, counts_x1={k: round(v * s) for k, v in c.items() if k not in ("m",)},
                         METHOD={k: round(v, 3) for k, v in P.items()},
                         METHOD_C1F={k: round(v, 3) for k, v in F1.items()}, FLOOR={k: round(v, 3) for k, v in Q.items()},
                         code_space_max=round(cs[0], 3)))
    for fam in ("static4", "static6", "static8"):
        per = []
        for r in R:
            c = fam_counts([r], fam)
            per.append((r["id"], round(price(c, "METHOD")["net_reuse@3.77"], 1), round(price(c, "METHOD")["net_reuse@4.45"], 1)))
        print(f"per-block x1-equivalent METHOD net (reuse) @3.77/@4.45, {fam}: {per}")
    json.dump(rows, open("price2.json", "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1:])
