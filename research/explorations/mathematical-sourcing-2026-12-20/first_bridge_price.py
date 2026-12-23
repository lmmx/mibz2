#!/usr/bin/env python3
"""Price the First Bridge: Nested Referenced First-Return Induction.

Uses exact held-out 116-block counts for Chain 1 (L -> B1 [fixed:GF:1:4] -> B2 ["])
and exact 233-block Wikidata counts from census-233.txt for Chain 2 (L -> Open(L=16) -> B2).

Compares whole-bill costs (L1 build, L2 referenced build, outer m2 chase + refChases=m1,
dict1 emission) using research/cost-map/plan.py against actual parent baselines:
  - 10t_par_fused (#3762/#3801): 109.08 ms measured (110.04 ms plan.py)
  - worker-kernel-stack (#3772): 101.13 ms measured (100.98 ms plan.py)
  - 10t_direct (fresh-buffer decode_parallel): 193.56 ms measured
"""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))

from plan import CostPlanner, IdeaSpec, OUT_BYTES_X4, apply_composition_overlap  # noqa: E402

HELD_OUT_BYTES = 104_398_845.0
OPEN_X1_BYTES = 209_697_662.0
SCALE_116_TO_233 = OPEN_X1_BYTES / HELD_OUT_BYTES

# Chain 1: exact 116-block held-out counts (scaled to 1x = 233 Open blocks)
CENSUS_116 = {
    "B1_rows": 25_491_111.0,
    "B1_groups": 1_546_491.0,
    "B1_tape_instr": 10_108_889.0,
    "B2_rows": 15_667_773.0,
    "B2_nested_tape_instr": 3_194_395.0,
    "B2_open_V": 1_769_220.0,
}
C1 = {k: v * SCALE_116_TO_233 for k, v in CENSUS_116.items()}

# Chain 2: exact 233-block counts from census-233.txt (233/233 single-cycle, sum_refs == m1)
OPEN_M1 = 26_567_581.0
CHAIN2 = [
    ("quote (\")", 2_687_898.0, 0.7400, 731_505.0, 17_211_548.0),
    ("top-1 F", 2_689_041.0, 0.7395, 733_161.0, 17_210_595.0),
    ("top-4 F", 6_813_783.0, 0.8990, 1_785_615.0, 13_353_522.0),
    ("top-16 F", 18_888_024.0, 0.9973, 745_693.0, 2_601_324.0),
]


def main() -> None:
    planner = CostPlanner(build="default")
    pr = planner.atlas_primitives
    base = planner.predict(IdeaSpec(name="base_10t_par_fused"), mode="10t_par_fused")
    base_cpu_x4 = base["baseline"]["total_cpu_ms"]
    base_wall_x4 = base["baseline"]["wall_ms"]
    kappa = base["predicted"]["kappa_worker"]  # 0.104

    st = base["stages"]
    open_ctor_x4 = sum(st[k]["base_ms"] for k in ("pass1", "elim_construct", "elimination", "elim_seal", "wiring"))
    open_chase_x4 = st["chase_or_walk"]["base_ms"]
    open_ss_x4 = st["spell_settle"]["base_ms"]
    settle_crc_x4 = 0.24 * open_ss_x4
    open_spell_x4 = 0.76 * open_ss_x4
    surround_x4 = base_cpu_x4 - (open_ctor_x4 + open_chase_x4 + open_spell_x4)

    print("=== PARENT BASELINES (Wikidata x4 = 838.80 MB, i9-10900K) ===")
    print(f"  10t_par_fused (plan.py): {base_wall_x4:.2f} ms ({OUT_BYTES_X4/1e9/(base_wall_x4/1e3):.2f} GB/s), CPU={base_cpu_x4:.2f} ms, kappa={kappa:.4f}")
    print(f"  10t_par_fused (#3762):   109.08 ms (7.69 GB/s)  |  worker-kernel-stack (#3772): 101.13 ms (8.29 GB/s)")
    print(f"  10t_direct (fresh):      193.56 ms (4.33 GB/s)  |  A1 retained ranks (#3786):     94.49 ms (8.88 GB/s)")
    print(f"  Open span x4 CPU: ctor={open_ctor_x4:.1f}  chase={open_chase_x4:.1f}  spell={open_spell_x4:.1f}  (surround+settle={surround_x4:.1f})")
    print()

    # Chain 1: L -> B1 -> B2
    m1 = C1["B1_rows"]
    v2 = C1["B2_open_V"]
    l1_wf_opt = 4.0 * (C1["B1_tape_instr"] * pr["rank_wavefront_op"]["ns_10t"] / 1e6)
    l1_wf_w2 = 4.0 * (233 * 1.77 * 0.43)
    l2_wf_opt = 4.0 * (C1["B2_nested_tape_instr"] * pr["rank_wavefront_op"]["ns_10t"] / 1e6)
    v2_chase = 4.0 * (v2 * pr["rand_hop_mlp_open_l1"]["ns_10t"] / 1e6)
    ref_read_opt = 4.0 * (m1 * 0.35 / 1e6)
    ref_tree_walk = 4.0 * (m1 * pr["rand_hop_mlp_open_l2"]["ns_10t"] / 1e6)
    dict1_opt = 4.0 * (m1 * pr["word_copy_le16"]["ns_10t"] / 1e6)
    dict1_l2 = 4.0 * (m1 * (pr["word_copy_le16"]["ns_10t"] + 0.65) / 1e6)

    print("=== CHAIN 1: L -> B1 (fixed:GF:1:4) -> B2 (\") [parent: 10t_par_fused 110.04 ms] ===")
    for name, c1, c2, ch, em in [
        ("Open baseline (L=16)", open_ctor_x4, 0.0, open_chase_x4, open_spell_x4),
        ("Chain 1 Ref-Inline (optimistic wf)", l1_wf_opt, l2_wf_opt, v2_chase + ref_read_opt, dict1_opt),
        ("Chain 1 Ref-Inline (W2 scaled + L2 dict)", l1_wf_w2, l2_wf_opt, v2_chase + ref_read_opt, dict1_l2),
        ("Chain 1 Ref-Tree (parent chain)", l1_wf_opt, l2_wf_opt, v2_chase + ref_tree_walk, dict1_l2),
        ("Chain 1 FREE L1+L2 ctor ceiling", 0.0, 0.0, v2_chase + ref_read_opt, dict1_opt),
    ]:
        tot = surround_x4 + c1 + c2 + ch + em
        w_adj, _ = apply_composition_overlap(base_wall_x4, tot * kappa)
        print(f"  {name:42s} C1={c1:5.1f} C2={c2:5.1f} Ch+R={ch:5.1f} Em={em:5.1f} -> {w_adj:6.2f} ms ({w_adj/base_wall_x4:.3f}x)")
    print()

    # Chain 2: L -> Open(LIMIT=16) -> B2 (EXACT 233-block census counts)
    print("=== CHAIN 2: L -> Open(LIMIT=16) -> B2 [EXACT 233-block counts, sum_refs == m1 == 26.57M] ===")
    print("  Ref-Inline (u16 tape): L2 build writes `distinct_ref_toks` u16s + `m2` offsets/inline8 handles;")
    print("  consumer chases `m2` random hops + reads `m1 = 26.57M` sequential u16 refs + emits conserved Open dict1.")
    for label, m2, inl8_frac, d_words, d_toks in CHAIN2:
        # Chase price from L2 residency:
        # quote/top-1 (~11.5k rows/blk -> 45 KiB, L2-hit 1.33 ns/row)
        # top-4 (~29.2k rows/blk -> 114 KiB, L2-hit 1.33 ns/row)
        # top-16 (~81.1k rows/blk -> 317 KiB, L2->L3 ~2.5 ns/row or conservative 1.39 ns/row)
        blk_kb = (m2 / 233.0) * 4.0 / 1024.0
        ch_ns = 0.67 if blk_kb <= 32.0 else (1.33 if blk_kb <= 256.0 else 1.39)
        chase2_x4 = 4.0 * (m2 * ch_ns / 1e6)
        # Sequential ref read (0.25 ns/u16 optimistic SIMD/unrolled, 0.52 ns/u16 typical w/ dispatch)
        ref_read_opt_x4 = 4.0 * (OPEN_M1 * 0.25 / 1e6)
        ref_read_typ_x4 = 4.0 * (OPEN_M1 * 0.52 / 1e6)
        # L2 construction: must at minimum touch all m1=26.57M rows (1 sequential hop/read + hash/dedup d_words!)
        # Optimistic L2 build = 1.0 ns/row over m1 (way below Open's 3.38 ns/row) + hash_intern_word?
        # Charge bare minimum: sequential walk/write d_toks*2B (no hash!) + per-row m1 classify (1.5 ns/row)
        l2_min_ctor_x4 = 4.0 * (OPEN_M1 * 1.50 / 1e6 + d_toks * 0.15 / 1e6)
        l2_real_ctor_x4 = 4.0 * (OPEN_M1 * 2.50 / 1e6 + d_words * 65.0 / 1e6)

        # Free-L2 ceiling (L2_ctor = 0, ref_read = 0.25 ns/u16)
        free_tot = surround_x4 + open_ctor_x4 + chase2_x4 + ref_read_opt_x4 + open_spell_x4
        w_free, _ = apply_composition_overlap(base_wall_x4, free_tot * kappa)
        # Min-L2 paid
        min_tot = surround_x4 + open_ctor_x4 + l2_min_ctor_x4 + chase2_x4 + ref_read_opt_x4 + open_spell_x4
        w_min, _ = apply_composition_overlap(base_wall_x4, min_tot * kappa)
        # Realistic-L2 paid (hash interning d_words at 65 ns/word)
        real_tot = surround_x4 + open_ctor_x4 + l2_real_ctor_x4 + chase2_x4 + ref_read_typ_x4 + open_spell_x4
        w_real, _ = apply_composition_overlap(base_wall_x4, real_tot * kappa)

        l2_budget = (open_chase_x4 - chase2_x4) - ref_read_opt_x4
        print(
            f"  {label:10s}: m2={m2/1e6:5.2f}M ({blk_kb:5.1f}K/b) d_toks={d_toks/1e6:5.2f}M "
            f"| chase={chase2_x4:5.1f} refR={ref_read_opt_x4:4.1f} | "
            f"budget={l2_budget:5.1f} vs minC2={l2_min_ctor_x4:5.1f} realC2={l2_real_ctor_x4:5.1f} | "
            f"free={w_free:6.2f} min={w_min:6.2f} real={w_real:6.2f} ms"
        )
    print()
    print("  vs worker-kernel-stack (101.13 ms, -9.0 ms from 10t_par_fused):")
    print("    Chain 2 quote(\") free-L2 saves ~8.7 ms wall (-7.9%), BUT even bare min L2 ctor (170 ms x4)")
    print("    exceeds its entire 106.8 ms x4 break-even budget by 1.59x (and realistic hash-intern ctor by 4.3x!).")
    print("    Verdict on First Bridge: STOP on BOTH Chain 1 and Chain 2 (exact killing count & price named).")


if __name__ == "__main__":
    main()
