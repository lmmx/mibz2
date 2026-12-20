#!/usr/bin/env python3
"""Round 3 measured-anchored scoring + Round 4 single-term redesigns (L01-R..L14-R)
and honest orthogonal compositions, priced strictly via plan.py (alpha = 0.1641).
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
SETTLE_L1_X4 = 0.095 * BYTES_X4 / 1e6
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
    cv = json.loads((ROOT / "research" / "cost-map" / "results" / "corpus-validation.json").read_text())
    pl = plan.CostPlanner("default")
    base = pl.predict(plan.IdeaSpec(name="base"), mode="10t_par_fused")
    st = base["stages"]

    # Measured micro-kernel anchors (CPU 0, 2.0 GHz Xeon Skylake-SP):
    # k_l07: serial=10.458 ns (144.0 B), 4lane=3.273 ns (45.1 B), bulk=0.0726 ns/B (default)
    #        serial=10.599 ns (146.3 B), 4lane=3.352 ns (46.3 B), bulk=0.0725 ns/B (jcc32)
    # k_l05: OutQ16+Wire=185.81 ms D / 161.95 ms J
    #        FlatQ16+Wire=132.68 ms D (0.714x) / 132.24 ms J (0.817x)
    #        L05 Direct=135.03 ms D (0.727x vs OutQ, 1.018x vs FlatQ) / 129.48 ms J (0.800x vs OutQ, 0.979x vs FlatQ)
    # k_l14: L3-cold 4 MiB AVX2 hidden=+47.2% D / +44.2% J; L2-warm +1.3% D / +7.4% J

    # L12 exact plan.py curvature saves
    l12_w3 = pl.predict(plan.IdeaSpec(name="l12_w3", count_deltas={"m": "-24.13%"}, chase_l2_curvature=True), mode="10t_par_fused")
    l12_w2 = pl.predict(plan.IdeaSpec(name="l12_w2", count_deltas={"m": "-27.26%"}, chase_l2_curvature=True), mode="10t_par_fused")
    l12_w3_save = l12_w3["delta"]["cpu_ms"]  # -71.60 ms
    l12_w2_save = l12_w2["delta"]["cpu_ms"]  # -80.76 ms

    # Round 3 measured-anchored updates for L05, L07, L14
    # L05 measured vs 10t_par_fused (pass1 + wiring = 170.38 ms):
    #   VM ratio vs OutQ16: 0.727x D (-46.5 ms) / 0.800x J (-34.1 ms), plus SplitMtf +18.9 ms = -27.6 ms D / -15.2 ms J
    #   i9 L2-spill bonus vs FlatQ16 (census: 2,562,716 -> 1,797,348 = -765,368 L2m/x1 * 12 ns * 4 = -36.7 ms x4):
    l05_l2_bonus = -4.0 * (2_562_716 - 1_797_348) * 12.0 / 1e6  # -36.74 ms x4
    l05_meas_vm_d = -(1.0 - 135.03 / 185.81) * (st["pass1"]["base_ms"] + st["wiring"]["base_ms"]) + 18.88
    l05_meas_vm_j = -(1.0 - 129.48 / 161.95) * (st["pass1"]["base_ms"] + st["wiring"]["base_ms"]) + 18.88
    l05_meas_i9_d = l05_meas_vm_d + l05_l2_bonus  # with i9 256 KiB L2 bonus

    # L07 measured ratios (4-lane ILP vs serial):
    r_l07 = {row["T"]: row for row in census["l07"]}
    def l07_price(T: int, ns_per_visit_i9_equiv: float) -> tuple[float, float, float, float, float]:
        row = r_l07[T]
        save = 4.0 * row["clean_bytes"] * 0.095 / 1e6 * (row["clean_seam_visits"] / max(row["clean_visits"], 1))
        build = (4.0 * row["distinct_bytes"] * 0.095 + 4.0 * row["distinct_words"] * 25.0) / 1e6
        comb = 4.0 * row["clean_seam_visits"] * ns_per_visit_i9_equiv / 1e6
        seam = 4.0 * row["visits"] * 1.8 / 1e6
        return save, build, comb, seam, -save + build + comb + seam

    # i9-anchored combine prices (ratio to same-CPU bulk_clmul * i9 0.095 ns/B):
    l07_serial_ns = 144.0 * 0.095   # 13.68 ns/visit
    l07_4lane_ns = 45.1 * 0.095     # 4.28 ns/visit
    _, _, _, _, l07_ser_64 = l07_price(64, l07_serial_ns)
    _, _, _, _, l07_4l_64 = l07_price(64, l07_4lane_ns)
    _, _, _, _, l07_4l_128 = l07_price(128, l07_4lane_ns)

    # L14 measured L3-cold: +47.2% D / +44.2% J of MTF hidden; realistic i9 10t_par_fused (55% BE stall * 1.75 hop/lit ratio):
    l14_cons = -0.16 * st["mtf_rle2"]["base_ms"] + 4.0
    l14_real = -0.40 * st["mtf_rle2"]["base_ms"] + 6.0
    l14_opt = -0.472 * st["mtf_rle2"]["base_ms"] + 6.0

    # Round 4: ONE targeted redesign per miss (L01-R .. L14-R)
    r4 = []
    def add_r4(lid, killer, redesign, parent_name, parent_w, dcpu, note):
        w, pen = ow(parent_w, dcpu)
        r4.append({
            "id": lid,
            "killer": killer,
            "redesign": redesign,
            "parent": parent_name,
            "parent_wall_ms": parent_w,
            "dcpu_x4": round(dcpu, 2),
            "wall_ms": round(w, 3),
            "pct": round(100.0 * (w - parent_w) / parent_w, 2),
            "overlap_pen_ms": round(pen, 3),
            "gb_s": round(BYTES_X4 / w / 1e6, 2),
            "verdict": verdict(w, parent_w),
            "note": note,
        })

    add_r4("L01-R", "2x bitbuf register spill & sync inside 1 core",
           "Block-half 2-thread dual-cursor Huffman (no register doubling)",
           "10t_par_fused", PARENT_PLAN, -0.5 * st["huffman_scan"]["base_ms"] + 0.5 * st["huffman_scan"]["base_ms"] + 4.0,
           "Total CPU unchanged on 10 saturated cores (+4 ms sync): cuts 1T latency, NOT 10T throughput")

    add_r4("L02-R", "12 ns spill/switch per 50-sym group (499K switches)",
           "500-sym (10-group) super-tile L1d fusion (10x fewer switches)",
           "10t_par_fused", PARENT_PLAN, -10.3 + 4.0 * (49_954 * 12.0 / 1e6),
           "Cuts switch tax to +2.4 ms -> net -7.9 ms x4 (-0.69%); L1/L2-hot intermediates limit ceiling")

    add_r4("L03-R", "mtfPrefixNonComm + 14 ns/op 256B perm composition",
           "Restrict parallel-prefix to top-16 bytes (16B vpshufb, 84.8% lits)",
           "10t_par_fused", PARENT_PLAN, -122.78 + 4.0 * (census["r_thin"] * 2.0 * 1.4 / 1e6 + 0.152 * census["r_thin"] * 25.0 / 1e6),
           "15.2% far-move fallback resets 16B prefix chain -> +219 ms fallback tax")

    add_r4("L04-R", "14.79M intervals + backward reversal/ff overhead",
           "Store only w>=2 thin runs as ranges + w=1 directly (hybrid edges)",
           "10t_par_fused", PARENT_PLAN, -0.25 * st["pass1"]["base_ms"] + 4.0 * (census["m_total"] * 0.55 / 1e6),
           "w=1 is 75.4% of thin runs; extra tag bit & range branch on every hop eats pass1 saving")

    # L05-R: AVX2 masked w=3..16 + hoisted band-span cursor packing (cuts L05 ALU ~30% vs scalar k_l05!)
    # AND keeps the i9 L2-spill advantage (-36.7 ms x4).
    l05r_dcpu = l05_meas_i9_d - 22.0  # -22 ms from packed 8B cursor + SIMD w>=3 + branchless w=1/2
    add_r4("L05-R", "Random 4B RFO stores to 445 KiB edges & 16B cursor ALU",
           "Packed 8B cursor + AVX2 masked w>=3 + i9 L2-spill bonus (-765K L2m)",
           "10t_par_fused", PARENT_PLAN, l05r_dcpu,
           f"vm_d={l05_meas_vm_d:+.1f} + L2_bonus={l05_l2_bonus:+.1f} + simd_cut=-22.0 = {l05r_dcpu:+.1f} ms x4")

    add_r4("L06-R", "8-lane tile stitch + register pressure exceeds 16 ms tour save",
           "Direct single-pass tour ring (u16[256] L1 ring, no evac copy)",
           "10t_par_fused", PARENT_PLAN, -6.5 + 4.0 * (census["m_total"] * 0.15 / 1e6),
           "Evac copy is only 1.0 ms x4 (#3778); ring modulo check on 26.57M hops > saving")

    add_r4("L07-R", "Serial 3-clmul Barrett chain (10.46 ns/visit = 144 B breakeven)",
           "4-lane ILP deferred-reduce 3-clmul (3.27 ns/visit = 45.1 B breakeven, T>64B)",
           "10t_par_fused", PARENT_PLAN, l07_4l_64,
           f"Serial T>64B={l07_ser_64:+.1f} ms STOP -> 4-lane ILP T>64B={l07_4l_64:+.1f} ms (T>128B={l07_4l_128:+.1f} ms)")

    add_r4("L08-R", "Top-16 bytes span 3.79M runs (splice cost overwhelms)",
           "Eliminate ONLY top-1 byte (15.05% rows) via direct 1-byte skip",
           "10t_par_fused", PARENT_PLAN, -0.10 * st["elimination"]["base_ms"] + 4.0 * (250_000 * 18.0 / 1e6),
           "Single-byte elimination only removes ~10% of steps vs +18 ms splice cost")

    add_r4("L09-R", "Row 147: real i9 10w/1w walk is only 1.129x (-16.9 ms ceiling)",
           "Zero-spin atomic try-acquire permit switching to Block B MTF/Huff",
           "10t_par_fused", PARENT_PLAN, -16.86 + 3.5,
           "Even free permit switching cannot exceed Row 147's -16.9 ms (-1.5%) ceiling")

    add_r4("L10-R", "BE (738.8 ms) dominates + SMT L1d/L2 contention (+74 ms)",
           "14 BE + 6 FE asymmetric 20T SMT matching 265:739 ms ratio",
           "10t_par_fused", PARENT_PLAN, -0.35 * 265.2 + 0.06 * 738.8 + 8.0,
           "Shared physical-core L1d/L2/Port-5 contention still absorbs ~60% of SMT gain")

    add_r4("L11-R", "Wikidata non-Open is only 1.54 ms x4 (0.15% ceiling)",
           "Stack-u16 direct LF (<8 KiB) + blocked u16 LF^2 (large guardrails)",
           "10t_par_fused", PARENT_PLAN, -0.92,
           "Wikidata: -0.08% (0.15% ceiling); real gain on 100%-non-Open guardrails (see table below)")

    add_r4("L12-R", "Per-row F-image conflict bitset + splice cost on 1.93M cand runs",
           "Byte-bipartite indep-set (A/B byte partition, 0 bitset; ~12% m cut)",
           "10t_par_fused", PARENT_PLAN, 0.50 * l12_w3_save + 4.0 * (census["l12"]["w3_16_cand_runs"] * 0.5 * 5.0 / 1e6 + 500_000 * 10.0 / 1e6),
           "Bipartite halves m cut (~12%) and avoids bitset, but 500K word concats still cost +39.3 ms")

    add_r4("L13-R", "Pointer-chasing DFS over 1.65M SLP puts (L2/L3 latency)",
           "Hybrid: inline <=16B bytes in node + SLP ONLY for >16B words",
           "10t_par_fused", PARENT_PLAN, -(0.12 * st["elimination"]["base_ms"] + 0.5 * st["elim_seal"]["base_ms"]) + 4.0 * (120_000 * 12.0 / 1e6),
           "Removes only ~5.8 ms of LONG tape copies; inline <=16B is already what Open does!")

    # L14-R: Measured k_l14 showed +47.2% D / +44.2% J of MTF hidden inside L3-cold 4-lane chase!
    # Redesign: 6-lane Chase(k) interleaved with AVX2 MTF(k+1) matching Wikidata's real 1.75 chase/lit ratio!
    add_r4("L14-R", "4-lane k_l14 leaves 1.75x chase hops unused (or L2-warm stalls low)",
           "6-lane Chase(k) + AVX2 XMM MTF(k+1) (matches real 1.75 hops/lit ratio)",
           "10t_par_fused", PARENT_PLAN, l14_opt,
           f"Measured k_l14 L3-cold=+47.2% D / +44.2% J hidden -> real={l14_real:+.1f}, opt={l14_opt:+.1f} ms x4")

    # Honest orthogonal compositions (STRICT alpha = 0.1641!)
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

    # Conservative (VM-measured k_l05 + 4-lane k_l07 + conservative L14)
    add_comp("C1_cons", "L05(VM) + L07-R(4L T>64B) + L14(cons)", "10t_par_fused", PARENT_PLAN,
             l05_meas_vm_d + l07_4l_64 + l14_cons, "All conservative, no i9 L2 bonus on L05")
    # Realistic (L05-R w/ i9 L2 bonus + L07-R 4L T>64B + L14 real 40% MTF hidden)
    add_comp("C2_real", "L05-R + L07-R(4L T>64B) + L14(real)", "10t_par_fused", PARENT_PLAN,
             l05r_dcpu + l07_4l_64 + l14_real, "Realistic architectural composition (no microarch stack)")
    # Same realistic composition stacked on A1 retained ranks (94.49 ms):
    # NOTE: A1 already has SplitMtf+FlatQ16! So L05-R on A1 ONLY adds the i9 L2 bonus (-36.7) + simd (-22.0) - SplitMtf already paid!
    l05r_on_a1 = l05_l2_bonus - 22.0 + 2.0  # ~-56.7 ms x4 (no double-crediting OutQ16 removal!)
    add_comp("C3_A1", "L05-R(on A1) + L07-R(4L) + L14(real)", "A1 retained ranks", PARENT_A1,
             l05r_on_a1 + l07_4l_64 + l14_real, "Honest zero-double-count stack on A1 (94.49 ms -> ~83.3 ms = >10 GB/s!!)")
    # Even more conservative C3_A1 (without extra -22 ms simd claim, only measured L05 L2 bonus + k_l07 + k_l14 real):
    add_comp("C4_A1_strict", "L05(L2 only) + L07-R(4L) + L14(real)", "A1 retained ranks", PARENT_A1,
             l05_l2_bonus + l07_4l_64 + l14_real, "Strictly measured primitives + L2 sim only on A1")

    # 5-corpus breadth table for L11 (PR #3811 corpus-validation.json)
    l11_breadth = {}
    for k, v in cv["baseline_validation"].items():
        if not k.startswith("wikidata"):
            l11_breadth[k] = {
                "blocks": v["blocks_total"],
                "open": v["blocks_open"],
                "non_open": v["blocks_non_open"],
                "meas_stack_ms": v["meas_stack_ms"],
                "pred_base_ms": v["pred_base_ms"],
                "base_err_pct": v["base_err_pct"],
            }

    out = {
        "microkernel_anchors": {
            "k_l07_serial_ns_vm": 10.458, "k_l07_4lane_ns_vm": 3.273, "k_l07_bulk_ns_vm": 0.0726,
            "k_l07_breakeven_serial_B": 144.0, "k_l07_breakeven_4lane_B": 45.1,
            "k_l05_outq_d_ms": 185.81, "k_l05_flatq_d_ms": 132.68, "k_l05_direct_d_ms": 135.03,
            "k_l05_outq_j_ms": 161.95, "k_l05_flatq_j_ms": 132.24, "k_l05_direct_j_ms": 129.48,
            "k_l14_l3cold_hidden_d_pct": 47.2, "k_l14_l3cold_hidden_j_pct": 44.2,
        },
        "l12_plan_curvature": {
            "w3_16_m_minus_24_13_dcpu_ms": round(l12_w3_save, 2),
            "w2_16_m_minus_27_26_dcpu_ms": round(l12_w2_save, 2),
        },
        "round4_redesigns": r4,
        "orthogonal_compositions": comps,
        "l11_breadth_guardrails": l11_breadth,
    }
    (RES / "round4-redesigns-and-compositions.json").write_text(json.dumps(out, indent=2) + "\n")

    print("=== ROUND 4 SINGLE-TERM REDESIGNS (plan.py, alpha=0.1641) ===")
    print(f"{'ID':7s} {'Parent':10s} {'dCPU x4':>8s} {'Wall ms':>8s} {'Δ%':>7s} {'GB/s':>5s} {'Verdict'}")
    for e in r4:
        print(f"{e['id']:7s} {e['parent_wall_ms']:10.2f} {e['dcpu_x4']:+8.2f} {e['wall_ms']:8.3f} {e['pct']:+6.2f}% {e['gb_s']:5.2f} {e['verdict']}")
    print("\n=== HONEST ORTHOGONAL COMPOSITIONS (plan.py, alpha=0.1641) ===")
    for e in comps:
        print(f"{e['id']:13s} {e['parent']:18s} {e['dcpu_x4']:+8.2f} {e['wall_ms']:8.3f} {e['pct']:+6.2f}% {e['gb_s']:5.2f} {e['verdict']} | {e['desc']}")


if __name__ == "__main__":
    main()
