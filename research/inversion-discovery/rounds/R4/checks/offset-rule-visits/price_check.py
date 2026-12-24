"""Check of R4 offset-rule-visits: RIF ledger recomputed from the decoder-view counts (rifc.py output).

Prices only from map/prices.md (row cited) and the inventor's sheet choices where they are sound:
  SAVE (pf, reuse-adjusted, as the inventor): near removed visits x 0.933 (chase 10T floor, s3), far x c_far
    (c_far = (1.433 - f_all*0.933)/(1 - f_all), chase pf 1.433 s3), + removed x spell 0.493*60.43ms/m = 1.121
    (plan.py weights, s3), - d_long x 0.267*60.43ms/1,707,792 = 9.448 (s3).
  floor-consistent SAVE: removed x (0.933 + 0.830) - d_long x 9.43 (R1 floors; release-prices:43).
  direct SAVE (stage prices): removed x (1.605 + 0.485*111.45ms/m) - d_long x 0.145*111.45ms/1,707,792 (s3).
  CONSTRUCTION, METHOD:
    C1 twin/eq scan: m x 0.2815 = cmp32_avx2 PER INPUT ELEMENT (catalogue: dp_stream_compact_vpermd_u32,
       ms_233 4.262 / 0.2815 ns = 15.14M = r elements scanned; s5) [inventor: (m - twins) x 0.282]
    C2 per selected twin run x 1.33 (rand_hop_mlp_open_l2, i9p:4961); walked removed rows and head rewrites
    x 0.214 (wire_row, i9p:5075); groups: inline 5.55, long 13.8 + 0.095/B (put_*, i9p:5033-5047);
    per-part alternative: inline parts x 0.52 (word_copy_le16 10T, i9p:4975) + long parts x 9.43 (long
    visit, release-prices:43) + long bytes x 0.017 (chunk32, i9p:4989); METHOD uses the larger.
    events x EV swept {2.85, 3.77, 4.45, 7.9, 10.86} (P9.3 SIMD L1/L2; x45/34; one L3 MLP hop i9p:4968;
    P9 scalar floor2; Open elimination step 10T i9f:162).
  A1 (inventor's conditional allowance): C1 at 0.05 ns/row.
usage: python3 price_check.py FILE.jsonl [...]
"""
import json
import sys

M1 = 26567581
BAR_PF, BAR_DI = 8.052, 10.58
CHASE, FLOOR_CHASE = 1.433, 0.933
SPELL = 0.493 * 60.43e6 / M1
LONG = 0.267 * 60.43e6 / 1707792
DI_VISIT = 1.605 + 0.485 * 111.45e6 / M1
DI_LONG = 0.145 * 111.45e6 / 1707792
EVS = (2.85, 3.77, 4.45, 7.9, 10.86)


def agg(R, fam):
    c = dict(m=0, twins=0, runs_sel=0, removed=0, near=0.0, near_all=0.0, events=0, heads=0, groups=0,
             groups_long=0, long_bytes=0, dict_bytes=0, d_long=0, parts_inl=0, parts_long=0)
    for r in R:
        f = r["fam"][fam]
        c["m"] += r["m"]
        c["twins"] += f["twins"]
        c["runs_sel"] += f["runs_sel"]
        c["removed"] += f["removed"]
        c["near"] += r[fam] * f["removed"]
        c["near_all"] += r["near_all"] * r["m"]
        for k in ("events", "heads", "groups", "groups_long", "long_bytes", "dict_bytes", "d_long"):
            c[k] += f[k]
        c["parts_inl"] += f["group_parts_inl"] if "group_parts_inl" in f else f["group_parts"] - f["group_parts_long"]
        c["parts_long"] += f["group_parts_long"]
    return c


def price(c, c1="cat", groups="max"):
    s = M1 / c["m"]
    f_all = c["near_all"] / c["m"]
    c_far = (CHASE - f_all * FLOOR_CHASE) / (1 - f_all)
    rem = c["removed"]
    save = c["near"] * FLOOR_CHASE + (rem - c["near"]) * c_far + rem * SPELL - c["d_long"] * LONG
    save_floor = rem * (FLOOR_CHASE + 0.830) - c["d_long"] * 9.43
    save_di = rem * DI_VISIT - c["d_long"] * DI_LONG
    c_far_di = (1.605 - f_all * FLOOR_CHASE) / (1 - f_all)
    save_di_reuse = (c["near"] * FLOOR_CHASE + (rem - c["near"]) * c_far_di + rem * (DI_VISIT - 1.605)
                     - c["d_long"] * DI_LONG)
    C1 = {"cat": c["m"] * 0.2815, "inv": (c["m"] - c["twins"]) * 0.282, "A1": c["m"] * 0.05}[c1]
    g_put = (c["groups"] - c["groups_long"]) * 5.55 + c["groups_long"] * 13.8 + c["long_bytes"] * 0.095
    g_part = c["parts_inl"] * 0.52 + c["parts_long"] * 9.43 + c["long_bytes"] * 0.017
    G = {"put": g_put, "part": g_part, "max": max(g_put, g_part)}[groups]
    fixed = C1 + c["runs_sel"] * 1.33 + rem * 0.214 + c["heads"] * 0.214 + G
    out = dict(save=save * s / 1e6, save_floor=save_floor * s / 1e6, save_direct=save_di * s / 1e6,
               C1=C1 * s / 1e6, groups_put=g_put * s / 1e6, groups_part=g_part * s / 1e6, fixed=fixed * s / 1e6,
               events_x1=c["events"] * s, removed_x1=rem * s, removed_per_m=rem / c["m"],
               ev_per_removed=c["events"] / rem, dict_kib_blk=c["dict_bytes"] / 1024,
               save_direct_reuse=save_di_reuse * s / 1e6)
    for ev in EVS:
        out[f"net@{ev}"] = (save - fixed - c["events"] * ev) * s / 1e6
        out[f"netdi@{ev}"] = (save_di - fixed - c["events"] * ev) * s / 1e6
    out["ev_bar_pf"] = (save - fixed - BAR_PF * 1e6 / s) / c["events"]
    out["ev_bar_di"] = (save_di - fixed - BAR_DI * 1e6 / s) / c["events"]
    out["ev_zero_pf"] = (save - fixed) / c["events"]
    out["ev_bar_pf_haircut"] = (save - fixed - BAR_PF / (1 - 0.1641) * 1e6 / s) / c["events"]
    out["ev_bar_di_reuse"] = (save_di_reuse - fixed - BAR_DI * 1e6 / s) / c["events"]
    return out


def main(files):
    R = [json.loads(l) for f in files for l in open(f)]
    ids = [r["id"] for r in R]
    print(f"blocks {ids} (n={len(R)}) m {sum(r['m'] for r in R):,} scale {M1 / sum(r['m'] for r in R):.3f}")
    rows = []
    for fam, c1, grp, label in (
            ("cont6_markonly", "inv", "put", "inventor model (oracle words, mark only, C1 per piece, groups by put)"),
            ("cont6_markonly", "cat", "put", "+ C1 per input element (catalogue unit)"),
            ("code6", "cat", "put", "+ code test + 96 anchors protected"),
            ("code6", "cat", "max", "+ groups max(put, per-part)  [corrected METHOD]"),
            ("code6", "A1", "max", "corrected, with A1 (C1 fused 0.05/row)"),
            ("cont6_markonly", "cat", "max", "relocated anchors (mark only), corrected METHOD"),
            ("cont6_markonly", "A1", "max", "relocated anchors (mark only), corrected, A1"),
            ("code4", "cat", "max", "code4 corrected METHOD"),
            ("code4", "A1", "max", "code4 corrected, A1"),
            ("code8", "cat", "max", "code8 corrected METHOD"),
            ("code8", "A1", "max", "code8 corrected, A1"),
    ):
        c = agg(R, fam)
        P = price(c, c1, grp)
        print(f"{label:72s} | rem/m {P['removed_per_m']:.3f} ev/rem {P['ev_per_removed']:.3f} ev x1 {P['events_x1'] / 1e6:5.2f}M"
              f" | save {P['save']:5.2f} fixed {P['fixed']:5.2f} (C1 {P['C1']:4.2f}, grp put {P['groups_put']:4.2f} part {P['groups_part']:4.2f})"
              f" | net@ " + " ".join(f"{P[f'net@{e}']:+6.2f}" for e in EVS)
              + f" | ev* bar {P['ev_bar_pf']:5.2f} (haircut {P['ev_bar_pf_haircut']:5.2f}) zero {P['ev_zero_pf']:5.2f} | direct save {P['save_direct']:5.2f} (reuse {P['save_direct_reuse']:5.2f}) net@7.9 {P['netdi@7.9']:+6.2f} ev* {P['ev_bar_di']:5.2f} (reuse {P['ev_bar_di_reuse']:5.2f})"
              f" | floor-save {P['save_floor']:5.2f}")
        rows.append(dict(fam=fam, c1=c1, groups=grp, label=label, **{k: round(v, 4) for k, v in P.items()}))
    # per-block corrected METHOD static6 nets
    per = []
    for r in R:
        P = price(agg([r], "code6"), "cat", "max")
        Q = price(agg([r], "code6"), "A1", "max")
        per.append((r["id"], round(P["net@3.77"], 1), round(P["net@7.9"], 1), round(Q["net@7.9"], 1)))
    print("per-block x1-equivalent code6 corrected net @3.77 / @7.9 / A1@7.9:", per)
    json.dump(rows, open(files[0].rsplit("/", 1)[0] + "/price_check.json" if "/" in files[0] else "price_check.json", "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1:])
