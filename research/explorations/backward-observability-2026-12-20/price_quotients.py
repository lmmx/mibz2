#!/usr/bin/env python3
"""Round 3 pricing of all proved LeanBwt.Observability quotients in research/cost-map/plan.py.

Records exact git HEAD pin before pricing, charges constructor + consumption + overlap
(COMPOSITION_OVERLAP_ALPHA = 0.1641), checks all three actual parents:
  1. 10t_par_fused (110.04 ms plan.py / 109.08 ms measured #3762; 3% gate <= 106.74 ms)
  2. worker-kernel-stack (102.47 ms plan.py / 101.13 ms measured #3772; 3% gate <= 99.39 ms)
  3. A1 retained ranks (94.49 ms measured #3786; 3% gate <= 91.66 ms; anchored delta model)
And states non-Open behavior (198/431 blocks, 8,895 B = 0.00424%, unchanged fallback path).
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))

from plan import COMPOSITION_OVERLAP_ALPHA, CostPlanner, IdeaSpec, OUT_BYTES_X4  # noqa: E402

# Exact 233-block Wikidata 1x counts from census-431.txt (0 residual vs i9-prices.json)
OPEN_M = 26_567_581.0
OPEN_N = 209_697_662.0
OPEN_RAW_RECS = 16_320_934.0
OPEN_MAX_RUNS = 15_141_602.0
OPEN_W127_EXTRA = 1_179_332.0
OPEN_THIN_RUNS = 14_386_587.0
OPEN_THIN_RAMP = 12_180_987.0
OPEN_STRIPS = 755_021.0
OPEN_STEPS = 2_668_970.0
OPEN_TAPE_PUTS = 2_221_584.0
OPEN_TAPE_PUT_BYTES = 35_940_635.0
OPEN_SURV_WORD_BYTES = 11_244_463.0
OPEN_DEAD_TAPE_FRAC = 1.0 - OPEN_SURV_WORD_BYTES / OPEN_TAPE_PUT_BYTES  # 0.6871
OPEN_RAW_BANDS = 816_102.0
OPEN_TRUE_MERGED_BANDS = 593_656.0
OPEN_MERGEABLE_BANDS = OPEN_RAW_BANDS - OPEN_TRUE_MERGED_BANDS  # 222,446 (27.26%)
OPEN_LIT_ROWS = 21_672_913.0
OPEN_TWO_STEP_INDEP = 7_122_743.0  # 26.81% of m
NON_OPEN_BLOCKS = 198
NON_OPEN_BYTES = 8_895


def fmt_row(res: dict, parent_label: str, parent_ms: float) -> str:
    w = res["predicted"]["wall_ms"]
    d_pct = 100.0 * (w / parent_ms - 1.0)
    gb_s = OUT_BYTES_X4 / 1e9 / (w / 1e3)
    ov = res["predicted"]["overlap_penalty_ms"]
    d_cpu = res["delta"]["cpu_ms"]
    gate = "PASS >=3%" if d_pct <= -3.0 else "FAIL <3%"
    return (
        f"{res['idea']:<52s} | {w:6.2f} ms ({d_pct:+6.2f}% vs {parent_label}, {gb_s:.2f} GB/s) "
        f"| ov={ov:4.2f} | cpuΔ={d_cpu:+7.2f} | {gate}"
    )


def main() -> None:
    pin = subprocess.check_output(["git", "rev-parse", "--short=9", "HEAD"], cwd=ROOT, text=True).strip()
    print(f"PIN={pin}  OVERLAP_ALPHA={COMPOSITION_OVERLAP_ALPHA}")
    print(f"NON_OPEN: {NON_OPEN_BLOCKS}/431 blocks ({NON_OPEN_BYTES} B = 0.00424%), unchanged fallback path")
    print()

    planner = CostPlanner(build="default")
    base_res = planner.predict(IdeaSpec(name="BASE: 10t_par_fused"), mode="10t_par_fused")
    base_wall = base_res["baseline"]["wall_ms"]
    mtf_ms = base_res["stages"]["mtf_rle2"]["base_ms"]
    p1_ms = base_res["stages"]["pass1"]["base_ms"]
    el_ms = base_res["stages"]["elimination"]["base_ms"]
    es_ms = base_res["stages"]["elim_seal"]["base_ms"]
    wr_ms = base_res["stages"]["wiring"]["base_ms"]
    ch_ms = base_res["stages"]["chase_or_walk"]["base_ms"]
    ss_ms = base_res["stages"]["spell_settle"]["base_ms"]

    print(f"PARENT 1: 10t_par_fused  plan.py={base_wall:.2f} ms (meas #3762: 109.08 ms) | 3% gate <= {base_wall*0.97:.2f} ms")
    print(f"  stage CPU x4: mtf={mtf_ms:.2f} p1={p1_ms:.2f} elim={el_ms:.2f} seal={es_ms:.2f} wire={wr_ms:.2f} chase={ch_ms:.2f} spell_settle={ss_ms:.2f}")

    # Worker kernel stack (#3772: 102.47 ms plan.py / 101.13 ms measured)
    stk_kw = dict(
        impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
        price_deltas={"wiring": "0.65x", "chase_or_walk": "0.80x"},
    )
    stk_res = planner.predict(IdeaSpec(name="PARENT 2: worker-kernel-stack", **stk_kw), mode="10t_par_fused")
    stk_wall = stk_res["predicted"]["wall_ms"]
    print(f"PARENT 2: worker-kernel-stack  plan.py={stk_wall:.2f} ms (meas #3772: 101.13 ms) | 3% gate <= {stk_wall*0.97:.2f} ms")

    # A1 retained ranks (#3786: 94.49 ms measured; approximate in plan.py using stack + split/rank deltas)
    # Use measured 94.49 ms as the anchor and apply incremental stage CPU delta * (1 - alpha) / 10
    a1_meas = 94.494
    print(f"PARENT 3: stack+split-flatq+A1 (meas #3786: {a1_meas:.2f} ms) | 3% gate <= {a1_meas*0.97:.2f} ms")
    print()

    # ============================================================
    # 1. B2 -> B3 Push-Back (mtfToDomGap_eq_scanDom + w127 merge)
    # ============================================================
    print("=== B2->B3: DIRECT MTF -> GAP_PROFILE + FLATQ FUSION (Pass1Induction.lean) ===")
    # Deleting 14.39M thin-run records (28.77 MB x1 / 115.1 MB x4) and fusing Pass 1 into MTF:
    # (a) w127 merge only: cuts 1.18M / 16.32M = -7.23% of pass1 (already largely in SplitMtf #3780)
    b3_specs = [
        IdeaSpec(name="B3-w127: merge 1.18M w127 splits only", count_deltas={}),  # reference
        IdeaSpec(name="B3-fuse (FREE pass1=0 ceiling!)", price_deltas={"pass1": "0.00x"}),
        # Paid conservative: deleting 28.77MB thin-run write/read eliminates pass1's run decode & loop dispatch,
        # but MTF must still execute vmovdqu 32B store + FlatQ cursor bump + push_slow + GapProfile counter:
        # Estimate paid cost moved into mtf_rle2:
        #   - optimistic: +0.55 ns/thin_run (vmovdqu store + cursor bump, L1d-hot) = 31.65 ms x4
        #   - realistic:  +0.90 ns/thin_run (incl. push_slow + gap counter + GPR pressure) = 51.79 ms x4
        #   - pessimistic:+1.30 ns/thin_run (incl. OutQ chunk spills + thick branch) = 74.81 ms x4
        IdeaSpec(name="B3-fuse (paid opt: +0.55 ns/thin -> mtf)",
                 price_deltas={"pass1": "0.00x"}, extra_ms_x1=OPEN_THIN_RUNS * 0.55 / 1e6),
        IdeaSpec(name="B3-fuse (paid real: +0.90 ns/thin -> mtf)",
                 price_deltas={"pass1": "0.00x"}, extra_ms_x1=OPEN_THIN_RUNS * 0.90 / 1e6),
        IdeaSpec(name="B3-fuse (paid pess: +1.30 ns/thin -> mtf)",
                 price_deltas={"pass1": "0.00x"}, extra_ms_x1=OPEN_THIN_RUNS * 1.30 / 1e6),
        # On top of worker-kernel-stack (#3772):
        IdeaSpec(name="STACK + B3-fuse (FREE pass1=0 ceiling!)", impls=stk_kw["impls"],
                 price_deltas={**stk_kw["price_deltas"], "pass1": "0.00x"}),
        IdeaSpec(name="STACK + B3-fuse (paid real: +0.90 ns/thin)", impls=stk_kw["impls"],
                 price_deltas={**stk_kw["price_deltas"], "pass1": "0.00x"},
                 extra_ms_x1=OPEN_THIN_RUNS * 0.90 / 1e6),
    ]
    # Manually price w127 merge (-7.23% of pass1 = -8.84 ms x4)
    w127_res = planner.predict(IdeaSpec(name="B3-w127: merge 1.18M w127 (-7.23% p1)",
                                        price_deltas={"pass1": f"{1.0 - OPEN_W127_EXTRA/OPEN_RAW_RECS:.5f}x"}),
                               mode="10t_par_fused")
    print(fmt_row(w127_res, "par_fused", base_wall))
    for s in b3_specs[1:]:
        p_lbl, p_ms = ("stack", stk_wall) if s.name.startswith("STACK") else ("par_fused", base_wall)
        print(fmt_row(planner.predict(s, mode="10t_par_fused"), p_lbl, p_ms))

    # Incremental check vs A1 (#3786, 94.49 ms measured):
    # Note SplitMtf+FlatQ already ran pass1 in ~40-60 ms cheaper? Wait: #3780 cut 102.42 -> 101.53 ms (-0.89 ms),
    # and #3786 A1 cut 98.61 -> 94.49 ms (-4.12 ms by removing 2 absolute-strip passes).
    # So pass1's remaining thin-run queue emission (~80-90 ms x4 CPU?) is STILL present in A1!
    for label, added_ns in [("opt +0.55 ns/thin", 0.55), ("real +0.90 ns/thin", 0.90), ("pess +1.30 ns/thin", 1.30)]:
        # Conservative remaining pass1 CPU in A1 (excluding already-removed strip passes): ~95 ms x4
        rem_p1_x4 = 95.0
        moved_x4 = OPEN_THIN_RUNS * added_ns * 4.0 / 1e6
        net_cpu_delta = moved_x4 - rem_p1_x4
        net_wall_delta = (net_cpu_delta / 10.0) * (1.0 - (COMPOSITION_OVERLAP_ALPHA if net_cpu_delta < 0 else 0.0))
        new_w = a1_meas + net_wall_delta
        d_pct = 100.0 * (new_w / a1_meas - 1.0)
        gate = "PASS >=3%" if d_pct <= -3.0 else "FAIL <3%"
        print(f"  A1(#3786) + B3-fuse ({label:<18s})             | {new_w:6.2f} ms ({d_pct:+6.2f}% vs A1,    {OUT_BYTES_X4/1e9/(new_w/1e3):.2f} GB/s) | cpuΔ={net_cpu_delta:+7.2f} | {gate}")
    print("  NOTE: Guardrail risk flagged — SplitMtf (#3800) regressed runs.bz2 +14.59% paired (0/1 Open)!")
    print()

    # ============================================================
    # 2. B4 Induction -> Wiring (band merge + dead tape)
    # ============================================================
    print("=== B4: BAND MERGING (-27.26%) & DEAD-TAPE ELIMINATION (68.71%) (InductionWiring.lean) ===")
    # Band merge: 222,446 * 4 * 17.0 ns (wiring per-band slope) = 15.13 ms x4 CPU
    bm_save_x4 = OPEN_MERGEABLE_BANDS * 4.0 * 17.0 / 1e6
    # Dead tape: 68.71% of 35.94 MB x1 (98.78 MB x4) puts. At ~18% of elim (20.8 ms x4 CPU max)
    # (dead-ends.tsv row 15-16 already showed SLP is 1.08-1.56x SLOWER than FlatTape!)
    dt_free_x4 = el_ms * 0.18
    for name, save_x4, check_x4 in [
        ("B4-band-merge (FREE check, 17ns/band)", bm_save_x4, 0.0),
        ("B4-band-merge (paid +2.0 ns/raw_band)", bm_save_x4, OPEN_RAW_BANDS * 4.0 * 2.0 / 1e6),
        ("B4-dead-tape (FREE DAG, ~18% elim ceiling)", dt_free_x4, 0.0),
        ("B4-band+dead-tape (COMBINED FREE ceiling)", bm_save_x4 + dt_free_x4, 0.0),
        ("B4-band+dead-tape (paid merge+DAG)", bm_save_x4 + dt_free_x4, OPEN_RAW_BANDS * 4.0 * 2.0 / 1e6 + OPEN_TAPE_PUTS * 4.0 * 3.0 / 1e6),
    ]:
        r = planner.predict(IdeaSpec(name=name, extra_ms_x1=(check_x4 - save_x4) / 4.0), mode="10t_par_fused")
        print(fmt_row(r, "par_fused", base_wall))
    print()

    # ============================================================
    # 3. B5 Wiring -> Chase (two_step_indep_lit -26.81% m + S_m gauge)
    # ============================================================
    print("=== B5: 2-STEP LIT CONTRACTION (-26.81% m) & S_m GAUGE (WiringChase.lean) ===")
    m_drop_pct = -100.0 * OPEN_TWO_STEP_INDEP / OPEN_M  # -26.81%
    b5_specs = [
        IdeaSpec(name="B5-2step -26.81% m (FREE constructor ceiling!)", count_deltas={"m": f"{m_drop_pct:.2f}%"}),
        IdeaSpec(name="B5-2step -26.81% m (paid +3.5 ns/row_elim)", count_deltas={"m": f"{m_drop_pct:.2f}%"},
                 extra_ms_x1=OPEN_TWO_STEP_INDEP * 3.5 / 1e6),
        IdeaSpec(name="B5-2step -26.81% m (paid dead-end ctor 96ms x4)", count_deltas={"m": f"{m_drop_pct:.2f}%"},
                 extra_ms_x1=96.0 / 4.0),
        IdeaSpec(name="B5-2step -26.81% m (max ctor budget check: 4.5ns)", count_deltas={"m": f"{m_drop_pct:.2f}%"},
                 extra_ms_x1=OPEN_TWO_STEP_INDEP * 4.5 / 1e6),
        IdeaSpec(name="STACK + B5-2step -26.81% m (FREE ctor ceiling!)", **stk_kw,
                 count_deltas={"m": f"{m_drop_pct:.2f}%"}),
        IdeaSpec(name="STACK + B5-2step -26.81% m (paid +3.5ns/row_elim)", **stk_kw,
                 count_deltas={"m": f"{m_drop_pct:.2f}%"}, extra_ms_x1=OPEN_TWO_STEP_INDEP * 3.5 / 1e6),
        IdeaSpec(name="B5-F_kept 3B LF_m (#3813 Bridge I FREE ceiling)",
                 chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876),
    ]
    for s in b5_specs:
        p_lbl, p_ms = ("stack", stk_wall) if s.name.startswith("STACK") else ("par_fused", base_wall)
        print(fmt_row(planner.predict(s, mode="10t_par_fused"), p_lbl, p_ms))

    # Also compute exact break-even constructor cost per contracted row (vs par_fused and vs stack)
    free_pf = planner.predict(IdeaSpec(name="pf", count_deltas={"m": f"{m_drop_pct:.2f}%"}), mode="10t_par_fused")
    m_save_cpu_x4 = -free_pf["delta"]["cpu_ms"]
    print(f"  B5-2step gross m-side CPU saving (x4): {m_save_cpu_x4:.2f} ms ({m_save_cpu_x4 / (4*OPEN_TWO_STEP_INDEP/1e6):.2f} ns/eliminated row)")
    print(f"  3% wall gate budget vs par_fused (3.30 ms wall -> ~39.5 ms CPU x4 max net): max ctor = {m_save_cpu_x4 - 39.5:.2f} ms x4 ({(m_save_cpu_x4 - 39.5)/(4*OPEN_TWO_STEP_INDEP/1e6):.2f} ns/eliminated row)")
    print()

    # ============================================================
    # 4. B6 Chase -> Spelling (81.58% 2B->1B literal codes) & B7
    # ============================================================
    print("=== B6: TOUR-CODE LITERAL BYPASS (81.58% 2B->1B) & B7 SETTLE (ChaseSpelling.lean) ===")
    # 21.67M literal codes * 2 B = 43.35 MB x1 (173.4 MB x4) tour code writes+reads.
    # Dead-ends.tsv row 35 proved splitting lit vs nonlit causes ROB-flushing mispredictions (+7..+39%).
    # Even ideal branchless byte-code savings (~0.3 ns/lit = 26 ms x4 ceiling):
    b6_free = planner.predict(IdeaSpec(name="B6-lit-bypass (FREE branchless 0.3ns/lit ceil)",
                                       extra_ms_x1=-OPEN_LIT_ROWS * 0.30 / 1e6), mode="10t_par_fused")
    b6_paid = planner.predict(IdeaSpec(name="B6-lit-bypass (dead-ends#35 +10% A7 mispred)",
                                       price_deltas={"spell_settle": "1.10x"}), mode="10t_par_fused")
    print(fmt_row(b6_free, "par_fused", base_wall))
    print(fmt_row(b6_paid, "par_fused", base_wall))
    print("  B7 Settle: 86.19% clean 8KiB tiles already fused in spell_settle (-44% cycles); 0 non-canonical quartets.")
    print()

    # ============================================================
    # 5. Round 4: Measured-Anchored B3-fuse Calibration & Forecast Scoring
    #    (DERIVED VM-ratio projections from b3-ratio-233.txt, NOT physical i9 measurements!)
    # ============================================================
    print("=== ROUND 4: MEASURED-ANCHORED B3-FUSE (b3-ratio-233.txt, n=5 interleaved, SHA exact) ===")
    vm_def_a56a = 144.95
    vm_fold_a56a = 171.92
    vm_sf_a56a = 170.48
    ratio_fold_def = vm_fold_a56a / vm_def_a56a    # 1.1861x
    ratio_fold_sf = vm_fold_a56a / vm_sf_a56a      # 1.0084x
    # Also cross-check JCC-32B residual dissection (2026-11-28-a5a6a-residual-dissection.md):
    #   P2_mtf = 62.27 ms, P2_sink = 73.02 ms -> P2_sink / P2_mtf = 1.1726x
    jcc_sink_over_mtf = 73.02 / 62.27
    derived_sink_x4 = mtf_ms * jcc_sink_over_mtf   # 143.98 ms x4 CPU
    derived_sink_ns = derived_sink_x4 * 1e6 / (4.0 * OPEN_THIN_RUNS)

    print(f"  VM medians (generic x86-64, 233 Open blk): default_S={vm_def_a56a:.2f} ms, mtf_fold_FS={vm_fold_a56a:.2f} ms ({ratio_fold_def:.4f}x), split_flatq_S={vm_sf_a56a:.2f} ms (fold/sf={ratio_fold_sf:.4f}x)")
    print(f"  JCC-32B P2_sink/P2_mtf (2026-11-28 dissection): 73.02/62.27 = {jcc_sink_over_mtf:.4f}x -> derived P2_sink = {derived_sink_x4:.2f} ms x4 ({derived_sink_ns:.2f} ns/thin_run)")
    print()

    r4_specs = [
        IdeaSpec(name="R4 B3-fuse (VM-anchored fold/def=1.186x) [DERIVED]",
                 price_deltas={"pass1": "0.00x"},
                 extra_ms_x1=((mtf_ms + p1_ms) * ratio_fold_def - mtf_ms) / 4.0),
        IdeaSpec(name="R4 B3-fuse (JCC-anchored P2_sink=2.50ns) [DERIVED]",
                 price_deltas={"pass1": "0.00x"},
                 extra_ms_x1=derived_sink_x4 / 4.0),
        IdeaSpec(name="R4 STACK + B3-fuse (JCC P2_sink=2.50ns) [DERIVED]",
                 impls=stk_kw["impls"],
                 price_deltas={**stk_kw["price_deltas"], "pass1": "0.00x"},
                 extra_ms_x1=derived_sink_x4 / 4.0),
    ]
    for s in r4_specs:
        p_lbl, p_ms = ("stack", stk_wall) if "STACK" in s.name else ("par_fused", base_wall)
        print(fmt_row(planner.predict(s, mode="10t_par_fused"), p_lbl, p_ms))

    # Anchored delta vs A1 (#3786, 94.49 ms measured):
    # (a) VM-anchored fold/split-flatq ratio (1.0084x) on remaining A5+A6a (~217.8 ms x4 in A1):
    rem_a56a_a1_x4 = mtf_ms + 95.0  # 217.78 ms x4
    d_cpu_vm_sf = rem_a56a_a1_x4 * (ratio_fold_sf - 1.0)
    w_a1_vm_sf = a1_meas + d_cpu_vm_sf / 10.0
    print(f"  R4 A1(#3786) + B3-fuse (VM fold/sf=1.0084x)          | {w_a1_vm_sf:6.2f} ms ({100*(w_a1_vm_sf/a1_meas-1):+6.2f}% vs A1,    {OUT_BYTES_X4/1e9/(w_a1_vm_sf/1e3):.2f} GB/s) | cpuΔ={d_cpu_vm_sf:+7.2f} | FAIL <3%")

    # (b) JCC-anchored P2_sink (143.98 ms x4) replacing remaining pass1 (~95 ms x4 in A1):
    d_cpu_jcc_a1 = derived_sink_x4 - 95.0
    w_a1_jcc = a1_meas + d_cpu_jcc_a1 / 10.0
    print(f"  R4 A1(#3786) + B3-fuse (JCC P2_sink=2.50ns)          | {w_a1_jcc:6.2f} ms ({100*(w_a1_jcc/a1_meas-1):+6.2f}% vs A1,    {OUT_BYTES_X4/1e9/(w_a1_jcc/1e3):.2f} GB/s) | cpuΔ={d_cpu_jcc_a1:+7.2f} | FAIL <3%")
    print()

    print("=== ROUND 3 FORECAST SCORING (pre-registered pin 311fc159b) ===")
    for lbl, assumed_ns in [("opt", 0.55), ("real", 0.90), ("pess", 1.30)]:
        err_ns = derived_sink_ns - assumed_ns
        err_ms_x4 = err_ns * 4.0 * OPEN_THIN_RUNS / 1e6
        print(f"  B3-fuse ({lbl:<4s} +{assumed_ns:.2f} ns/thin): derived P2_sink = +{derived_sink_ns:.2f} ns/thin -> MISS = +{err_ns:.2f} ns/thin (+{err_ms_x4:.2f} ms CPU x4)")
    print("  NOTE: Round 3 underestimated the 256-stream OutQ16 scatter cost moved into MTF's loop.")
    print("  On current master (v0.5.33), NO proved observability quotient clears the >=3% paid paper gate.")


if __name__ == "__main__":
    main()
