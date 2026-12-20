#!/usr/bin/env python3
"""Re-score L05-R, L07-R, L14-R and compositions C1..C4 using ONLY the real-context
falsifier measurements from k_l05_r, k_l07_r, and k_l14_r (default & jcc32).

All walls priced strictly via research/cost-map/plan.py (alpha = 0.1641).
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))
import plan  # noqa: E402

RES = Path(__file__).resolve().parent / "results"
BYTES_X4 = 838_800_784.0
ALPHA = plan.COMPOSITION_OVERLAP_ALPHA  # 0.1641
KAPPA = 0.1040
PARENT_PLAN = 110.04038329820119
PARENT_A1 = 94.494


def ow(base: float, dcpu: float, alpha: float = ALPHA) -> tuple[float, float]:
    naive = base + KAPPA * dcpu
    return plan.apply_composition_overlap(base, naive, alpha=alpha)


def verdict(w: float, parent: float) -> str:
    pct = 100.0 * (w - parent) / parent
    if pct <= -10.0:
        return f"PASS ({pct:+.2f}%)"
    if pct <= -3.0:
        return f"INCR ({pct:+.2f}%)"
    return f"STOP ({pct:+.2f}%)"


def main() -> None:
    census = json.loads((RES / "census-233.json").read_text())
    pl = plan.CostPlanner("default")
    base = pl.predict(plan.IdeaSpec(name="base"), mode="10t_par_fused")
    st = base["stages"]

    # Raw measured falsifier outputs (CPU 0, 2.0 GHz Xeon Skylake-SP, exactness verified before timing)
    # 1. k_l05_r (233/233 exact edges[0..m], 15 rotated rounds)
    l05_r = {
        "default": {"flatq_avx2_ms": 40.50, "l05r_avx2_ms": 140.23, "ratio": 140.23 / 40.50,
                    "flatq_ns_run": 2.815, "l05r_ns_run": 9.747,
                    "flatq_ns_row": 1.525, "l05r_ns_row": 5.278},
        "jcc32":   {"flatq_avx2_ms": 40.20, "l05r_avx2_ms": 116.23, "ratio": 116.23 / 40.20,
                    "flatq_ns_run": 2.794, "l05r_ns_run": 8.079,
                    "flatq_ns_row": 1.513, "l05r_ns_row": 4.375},
    }
    # Census L2 miss delta vs FlatQ16+Wire (per x1 = 233 Open blocks):
    l2m_saved_x1 = 2_562_716 - 1_797_348  # 765,368 L2m/x1
    l05_l2_bonus_opt_391 = -4.0 * l2m_saved_x1 * 3.91 / 1e6   # -11.97 ms x4 (optimistic L2->L3 hit)
    l05_l2_bonus_sat_120 = -4.0 * l2m_saved_x1 * 12.0 / 1e6   # -36.74 ms x4 (10-core saturated L3 RFO)

    # Compare L05-R raw x4 delta vs FlatQ16+Wire (VM-measured ratio applied to pass1+wiring, OR raw x4!):
    # On VM x1: +99.73 ms D / +76.03 ms J -> raw x4 = +398.92 ms D / +304.12 ms J.
    # Also compute conservative ratio-scaled vs plan.py pass1+wiring (assuming A1/FlatQ is ~110 ms x4):
    l05_raw_dcpu_d = 4.0 * (140.23 - 40.50)  # +398.92 ms x4
    l05_raw_dcpu_j = 4.0 * (116.23 - 40.20)  # +304.12 ms x4
    p1w_ms = st["pass1"]["base_ms"] + st["wiring"]["base_ms"]  # 170.38 ms (OutQ16+Wire)
    # Even against a hypothetical 0.714x FlatQ16+Wire baseline (121.65 ms x4):
    flatq_p1w_est = p1w_ms * (132.68 / 185.81)  # 121.65 ms x4 (scalar ratio)
    l05_scaled_d_vs_flatq = flatq_p1w_est * (l05_r["default"]["ratio"] - 1.0)
    l05_scaled_j_vs_flatq = flatq_p1w_est * (l05_r["jcc32"]["ratio"] - 1.0)

    # 2. k_l07_r (233/233 exact CRC-32/BZIP2, 15 rounds, real 209.7 MB tours)
    # 4-lane ILP Barrett credit from k_l07: (10.458 - 3.273) = 7.185 ns/skip (D), (10.599 - 3.352) = 7.247 ns/skip (J)
    bulk_d, bulk_j = 35.97, 34.60
    l07_raw = [
        {"T": 64,  "d_ms": 57.69, "j_ms": 56.80, "gaps": 519_215, "gap_pct": 37.7, "avg_gap_B": 152.1, "skips": 657_642},
        {"T": 128, "d_ms": 53.85, "j_ms": 52.06, "gaps": 362_698, "gap_pct": 49.1, "avg_gap_B": 283.7, "skips": 395_228},
        {"T": 256, "d_ms": 43.82, "j_ms": 42.91, "gaps": 143_457, "gap_pct": 70.7, "avg_gap_B": 1032.9, "skips": 151_851},
    ]
    r_l07_c = {row["T"]: row for row in census["l07"]}
    l07_table = []
    for row in l07_raw:
        T = row["T"]
        credit_d = row["skips"] * (10.458 - 3.273) / 1e6
        credit_j = row["skips"] * (10.599 - 3.352) / 1e6
        adj_d = row["d_ms"] - credit_d
        adj_j = row["j_ms"] - credit_j
        build_x4 = (4.0 * r_l07_c[T]["distinct_bytes"] * 0.095 + 4.0 * r_l07_c[T]["distinct_words"] * 25.0) / 1e6
        l07_table.append({
            **row,
            "d_ratio_serial": round(row["d_ms"] / bulk_d, 3),
            "j_ratio_serial": round(row["j_ms"] / bulk_j, 3),
            "ilp4_credit_d_ms_x1": round(credit_d, 2),
            "ilp4_credit_j_ms_x1": round(credit_j, 2),
            "d_adj_4l_ms_x1": round(adj_d, 2),
            "j_adj_4l_ms_x1": round(adj_j, 2),
            "d_net_x4_no_build_ms": round(4.0 * (adj_d - bulk_d), 2),
            "j_net_x4_no_build_ms": round(4.0 * (adj_j - bulk_j), 2),
            "dict_build_x4_ms": round(build_x4, 2),
            "d_net_x4_total_ms": round(4.0 * (adj_d - bulk_d) + build_x4, 2),
            "j_net_x4_total_ms": round(4.0 * (adj_j - bulk_j) + build_x4, 2),
            "max_byte_save_x1_ms": round(bulk_d * (1.0 - row["gap_pct"] / 100.0), 2),
            "overhead_per_gap_4l_ns_d": round(((adj_d - bulk_d) + bulk_d * (1.0 - row["gap_pct"] / 100.0)) * 1e6 / row["gaps"], 1),
        })

    # 3. k_l14_r (real 24.97M Wikidata MTF+RLE2 syms, 26.57M 8-lane chase hops, exact match verified)
    l14_table = [
        {"cold_lanes": "2/8", "l3_pct": 25.0,  "d_chase": 92.87, "d_mtf": 225.77, "d_seq": 318.64, "d_inter": 419.49, "d_hidden_pct": -44.7,
         "j_chase": 132.53, "j_mtf": 277.37, "j_seq": 409.90, "j_inter": 594.35, "j_hidden_pct": -66.5, "note": "jcc32 2/8 showed VM jitter"},
        {"cold_lanes": "3/8", "l3_pct": 37.5,  "d_chase": 87.08, "d_mtf": 221.00, "d_seq": 308.08, "d_inter": 384.82, "d_hidden_pct": -34.7,
         "j_chase": 93.00, "j_mtf": 226.86, "j_seq": 319.86, "j_inter": 409.72, "j_hidden_pct": -39.6, "note": "Closest match to i9 32.04% L2 miss rate"},
        {"cold_lanes": "8/8", "l3_pct": 100.0, "d_chase": 86.06, "d_mtf": 231.11, "d_seq": 317.16, "d_inter": 365.48, "d_hidden_pct": -20.9,
         "j_chase": 86.85, "j_mtf": 229.04, "j_seq": 315.90, "j_inter": 380.46, "j_hidden_pct": -28.2, "note": "100% L3-cold upper bound"},
    ]
    # Scale the 3/8 real penalty to plan.py's mtf_rle2 (122.78 ms x4):
    l14_dcpu_3_8_d = -(-34.7 / 100.0) * st["mtf_rle2"]["base_ms"]  # +42.6 ms x4 slowdown
    l14_dcpu_3_8_j = -(-39.6 / 100.0) * st["mtf_rle2"]["base_ms"]  # +48.6 ms x4 slowdown
    l14_dcpu_8_8_d = -(-20.9 / 100.0) * st["mtf_rle2"]["base_ms"]  # +25.7 ms x4 slowdown

    # Re-score Round 4 compositions strictly with falsifier-measured numbers!
    # Also include L05-R sensitivity under optimistic (3.91 ns/L2m) vs saturated (12.0 ns/L2m) L2 bonus.
    comps = []
    def add_comp(cid, desc, p_name, p_w, dcpu, note):
        w, pen = ow(p_w, dcpu)
        comps.append({
            "id": cid, "desc": desc, "parent": p_name, "parent_wall_ms": p_w,
            "dcpu_x4": round(dcpu, 2), "wall_ms": round(w, 3),
            "pct": round(100.0 * (w - p_w) / p_w, 2),
            "overlap_pen_ms": round(pen, 3), "gb_s": round(BYTES_X4 / w / 1e6, 2),
            "verdict": verdict(w, p_w), "note": note,
        })

    # Pre-falsifier Round 4 values loaded verbatim from round4-redesigns-and-compositions.json
    r4_json = json.loads((RES / "round4-redesigns-and-compositions.json").read_text())
    r4_map = {e["id"]: e for e in r4_json["orthogonal_compositions"]}
    add_comp("C2_real_OLD", "Pre-falsifier L05-R + L07-R + L14(real)", "10t_par_fused", PARENT_PLAN,
             r4_map["C2_real"]["dcpu_x4"], "Superseded by real-context falsifiers")
    add_comp("C3_A1_OLD", "Pre-falsifier L05-R(A1) + L07-R + L14(real)", "A1 retained ranks", PARENT_A1,
             r4_map["C3_A1"]["dcpu_x4"], "Superseded by real-context falsifiers")

    # Post-falsifier honest numbers (BEST-case of D/J, i.e., jcc32 for L05-R & L07-R T>256B & default for L14 3/8!)
    l05r_j_best_391 = l05_raw_dcpu_j + l05_l2_bonus_opt_391  # +304.1 - 12.0 = +292.1 ms x4
    l05r_j_best_120 = l05_raw_dcpu_j + l05_l2_bonus_sat_120  # +304.1 - 36.7 = +267.4 ms x4
    l05r_d_raw_120 = l05_raw_dcpu_d + l05_l2_bonus_sat_120   # +398.9 - 36.7 = +362.2 ms x4
    l07r_best_256 = l07_table[2]["j_net_x4_total_ms"]        # best T>256B incl. dict build
    l07r_best_64 = l07_table[0]["j_net_x4_total_ms"]

    add_comp("C2_post_D_sat", "Post-falsifier D + 12 ns/L2m + L07 T>64B + L14 3/8", "10t_par_fused", PARENT_PLAN,
             l05r_d_raw_120 + l07_table[0]["d_net_x4_total_ms"] + l14_dcpu_3_8_d,
             "All three components are net regressions in real context")
    add_comp("C2_post_J_best", "Post-falsifier J + 12 ns/L2m + L07 T>256B + L14 3/8(D)", "10t_par_fused", PARENT_PLAN,
             l05r_j_best_120 + l07r_best_256 + l14_dcpu_3_8_d,
             "Most favorable corner across all 3 falsifiers still massive regression")
    add_comp("C3_A1_post_sat", "Post-falsifier on A1 (J, 12 ns/L2m, T>256B, L14 3/8)", "A1 retained ranks", PARENT_A1,
             l05r_j_best_120 + l07r_best_256 + l14_dcpu_3_8_d,
             "A1 already ships FlatQ16+Wire; L05-R still +267 ms slower even w/ 12 ns/L2m")
    add_comp("C3_A1_post_391", "Post-falsifier on A1 (J, 3.91 ns/L2m, T>256B, L14 3/8)", "A1 retained ranks", PARENT_A1,
             l05r_j_best_391 + l07r_best_256 + l14_dcpu_3_8_d,
             "Optimistic L2->L3 hit penalty (3.91 ns/L2m) makes L05-R even worse")
    add_comp("C_ratio_only", "Ratio-scaled L05-R(J) + 12 ns/L2m only (L07/L14 dropped)", "A1 retained ranks", PARENT_A1,
             l05_scaled_j_vs_flatq + l05_l2_bonus_sat_120,
             "Even dropping L07-R & L14-R completely and scaling L05-R ratio to plan.py")

    out = {
        "k_l05_r": {
            "measured": l05_r,
            "l2m_saved_vs_flatq_x1": l2m_saved_x1,
            "l2_bonus_3_91ns_x4_ms": round(l05_l2_bonus_opt_391, 2),
            "l2_bonus_12_0ns_x4_ms": round(l05_l2_bonus_sat_120, 2),
            "raw_dcpu_x4_default_ms": round(l05_raw_dcpu_d, 2),
            "raw_dcpu_x4_jcc32_ms": round(l05_raw_dcpu_j, 2),
            "scaled_dcpu_vs_flatq_d_ms": round(l05_scaled_d_vs_flatq, 2),
            "scaled_dcpu_vs_flatq_j_ms": round(l05_scaled_j_vs_flatq, 2),
            "net_with_12ns_raw_d_ms": round(l05r_d_raw_120, 2),
            "net_with_12ns_raw_j_ms": round(l05r_j_best_120, 2),
            "net_with_391ns_raw_j_ms": round(l05r_j_best_391, 2),
            "net_with_12ns_scaled_j_ms": round(l05_scaled_j_vs_flatq + l05_l2_bonus_sat_120, 2),
        },
        "k_l07_r": {
            "bulk_8kib_default_ms": bulk_d, "bulk_8kib_default_ns_B": 0.1715,
            "bulk_8kib_jcc32_ms": bulk_j,   "bulk_8kib_jcc32_ns_B": 0.1650,
            "thresholds": l07_table,
        },
        "k_l14_r": {
            "mixes": l14_table,
            "scaled_dcpu_3_8_d_ms": round(l14_dcpu_3_8_d, 2),
            "scaled_dcpu_3_8_j_ms": round(l14_dcpu_3_8_j, 2),
            "scaled_dcpu_8_8_d_ms": round(l14_dcpu_8_8_d, 2),
        },
        "compositions_re_scored": comps,
    }
    (RES / "round4-falsification.json").write_text(json.dumps(out, indent=2) + "\n")

    print("=== k_l05_r SENSITIVITY (x4 CPU ms vs FlatQ16+Wire AVX2) ===")
    print(f"  Raw x4: D={l05_raw_dcpu_d:+.2f} ms, J={l05_raw_dcpu_j:+.2f} ms")
    print(f"  L2 bonus (-765,368 L2m/x1): @3.91ns={l05_l2_bonus_opt_391:+.2f} ms, @12.0ns={l05_l2_bonus_sat_120:+.2f} ms")
    print(f"  Raw + 12.0ns: D={l05r_d_raw_120:+.2f} ms, J={l05r_j_best_120:+.2f} ms | Raw + 3.91ns J={l05r_j_best_391:+.2f} ms")
    print(f"  Ratio-scaled vs FlatQ16(121.65ms): D={l05_scaled_d_vs_flatq:+.2f}, J={l05_scaled_j_vs_flatq:+.2f} (+12ns -> {l05_scaled_j_vs_flatq + l05_l2_bonus_sat_120:+.2f} ms)")

    print("\n=== k_l07_r FRAGMENTED SHORT-GAP CRC (233/233 exact, bulk D=35.97 / J=34.60 ms) ===")
    for r in l07_table:
        print(f"  T>{r['T']:3d}B: D={r['d_ms']:5.2f} ({r['d_ratio_serial']:.3f}x), 4L-adj={r['d_adj_4l_ms_x1']:5.2f} ms | "
              f"J={r['j_ms']:5.2f}, 4L-adj={r['j_adj_4l_ms_x1']:5.2f} ms | "
              f"gaps={r['gaps']} (avg {r['avg_gap_B']}B), ovh/gap={r['overhead_per_gap_4l_ns_d']}ns | "
              f"net_x4(no build) D={r['d_net_x4_no_build_ms']:+.2f}/J={r['j_net_x4_no_build_ms']:+.2f} | "
              f"+build({r['dict_build_x4_ms']:.1f}) D={r['d_net_x4_total_ms']:+.2f}")

    print("\n=== k_l14_r REAL MTF+RLE2 + 8-LANE CHASE ===")
    for r in l14_table:
        print(f"  cold={r['cold_lanes']} ({r['l3_pct']:5.1f}% L3): D ratio={r['d_inter']/r['d_seq']:.3f}x (hidden={r['d_hidden_pct']:+.1f}%) | "
              f"J ratio={r['j_inter']/r['j_seq']:.3f}x (hidden={r['j_hidden_pct']:+.1f}%)")
    print(f"  Scaled to plan.py mtf_rle2 (122.78 ms x4): 3/8 D={l14_dcpu_3_8_d:+.2f} ms, J={l14_dcpu_3_8_j:+.2f} ms | 8/8 D={l14_dcpu_8_8_d:+.2f} ms")

    print("\n=== RE-SCORED COMPOSITIONS (plan.py, alpha=0.1641) ===")
    for c in comps:
        print(f"  {c['id']:16s} {c['parent']:18s} {c['dcpu_x4']:+8.2f} {c['wall_ms']:8.3f} {c['pct']:+6.2f}% {c['gb_s']:5.2f} {c['verdict']}")


if __name__ == "__main__":
    main()
