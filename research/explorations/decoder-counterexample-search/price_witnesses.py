#!/usr/bin/env python3
"""Round 4: Exact plan.py pricing of all generalized Lean-proved counterexample witnesses
(W1-W9 + C2.3) on the 233 Open Wikidata blocks (431 total; 198 non-Open = 8,895 B = 0.00424%).

Reports BOTH FREE ceiling (new operation = 0 ns) AND PAID estimate (calibrated i9-prices.json
and dead-ends.tsv measured floors) against ALL THREE actual parents:
  1. 10t_par_fused (plan.py 110.04 ms / meas #3762 109.08 ms; 3% gate <= 106.74 ms)
  2. worker-kernel-stack (plan.py 102.47 ms / meas #3772 101.13 ms; 3% gate <= 99.39 ms)
  3. stack + split-flatq + A1 retained-ranks (meas #3786 94.494 ms, KEEP #3822; 3% gate <= 91.66 ms)
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))

from plan import COMPOSITION_OVERLAP_ALPHA, CostPlanner, IdeaSpec, OUT_BYTES_X4  # noqa: E402


def fmt_row(label: str, w: float, parent_label: str, parent_ms: float, ov: float, cpu_d: float) -> str:
    d_pct = 100.0 * (w / parent_ms - 1.0)
    gb_s = OUT_BYTES_X4 / 1e9 / (w / 1e3)
    gate = "PASS >=3%" if d_pct <= -3.0 else "FAIL <3%"
    return (
        f"{label:<52s} | {w:6.2f} ms ({d_pct:+6.2f}% vs {parent_label:<9s}, {gb_s:.2f} GB/s) "
        f"| ov={ov:4.2f} | cpuΔ={cpu_d:+7.2f} | {gate}"
    )


def a1_anchor(a1_ms: float, cpu_delta_x4_ms: float) -> tuple[float, float]:
    """Apply overlap-attenuated CPU delta onto measured A1 (#3786) 94.494 ms anchor."""
    if cpu_delta_x4_ms < 0:
        eff = cpu_delta_x4_ms * (1.0 - COMPOSITION_OVERLAP_ALPHA)
        ov = -cpu_delta_x4_ms * COMPOSITION_OVERLAP_ALPHA / 10.0
    else:
        eff = cpu_delta_x4_ms
        ov = 0.0
    return a1_ms + eff / 10.0, ov


def main() -> None:
    census = json.loads((HERE / "results" / "wikidata-233-summary.json").read_text())
    b = census["baseline"]
    w1 = census["w1_reversed_elim"]
    w2 = census["w2_divmod"]
    w3 = census["w3_mtf_s2"]
    w5 = census["w5_tour_and_lz32k"]
    w6 = census["w6_cycle_cover"]
    w7 = census["w7_word_reuse"]
    w8 = census["w8_clean_rle1"]
    w9 = census["w9_forced_suffix"]

    pin = subprocess.check_output(["git", "rev-parse", "--short=9", "HEAD"], cwd=ROOT, text=True).strip()
    lines: list[str] = []
    def emit(s: str = "") -> None:
        lines.append(s)
        print(s)

    emit(f"PIN={pin}  OVERLAP_ALPHA={COMPOSITION_OVERLAP_ALPHA}")
    emit(f"NON_OPEN: {census['blocks_non_open']}/431 blocks ({census['non_open_n']} B = {100*census['non_open_n']/(b['open_n']+census['non_open_n']):.5f}%), unchanged fallback path")
    emit(f"MULTI_CYCLE: open={b['open_multi_cyc']}/233, non_open={census['non_open_multi_cyc']}/198")
    emit()

    # Check exact residual vs i9-prices.json
    planner = CostPlanner(build="default")
    c1 = planner.c1
    emit("=== 0-RESIDUAL CENSUS CHECK VS i9-prices.json ===")
    checks = [
        ("open_n", b["open_n"], int(c1["n"])),
        ("m", b["m"], int(c1["m"])),
        ("steps", b["steps"], int(c1["steps"])),
        ("bot_wins", b["bot_wins"], int(c1["bot_wins"])),
        ("top_wins", b["top_wins"], int(c1["top_wins"])),
        ("equal", b["equal"], int(c1["equal"])),
        ("strips", b["strips"], int(c1["strips"])),
        ("mtf_runs", b["mtf_runs"], int(c1["mtf_runs"])),
        ("out_bytes", b["out_bytes"], int(c1["out_bytes"])),
        ("rle1_runs", b["rle1_runs"], int(c1["rle1_runs"])),
    ]
    for name, got, exp in checks:
        diff = got - exp
        emit(f"  {name:<14s}: census={got:>12d}  i9-prices={exp:>12d}  residual={diff:+d}")
    emit()

    # Parents
    base_res = planner.predict(IdeaSpec(name="BASE: 10t_par_fused"), mode="10t_par_fused")
    base_wall = base_res["baseline"]["wall_ms"]
    stk_kw = dict(
        impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
        price_deltas={"wiring": "0.65x", "chase_or_walk": "0.80x"},
    )
    stk_res = planner.predict(IdeaSpec(name="PARENT 2: worker-kernel-stack", **stk_kw), mode="10t_par_fused")
    stk_wall = stk_res["predicted"]["wall_ms"]
    a1_wall = 94.494

    st = base_res["stages"]
    mtf_ms = st["mtf_rle2"]["base_ms"]
    p1_ms = st["pass1"]["base_ms"]
    el_ms = st["elimination"]["base_ms"]
    es_ms = st["elim_seal"]["base_ms"]
    wr_ms = st["wiring"]["base_ms"]
    ch_ms = st["chase_or_walk"]["base_ms"]
    ss_ms = st["spell_settle"]["base_ms"]
    huff_ms = st["huffman_scan"]["base_ms"]

    emit(f"PARENT 1: 10t_par_fused  plan.py={base_wall:.2f} ms (meas #3762: 109.08 ms) | 3% gate <= {base_wall*0.97:.2f} ms")
    emit(f"  CPU x4: huff={huff_ms:.2f} mtf={mtf_ms:.2f} p1={p1_ms:.2f} elim={el_ms:.2f} seal={es_ms:.2f} wire={wr_ms:.2f} chase={ch_ms:.2f} spell_settle={ss_ms:.2f}")
    emit(f"PARENT 2: worker-kernel-stack  plan.py={stk_wall:.2f} ms (meas #3772: 101.13 ms) | 3% gate <= {stk_wall*0.97:.2f} ms")
    emit(f"PARENT 3: stack+split-flatq+A1 (meas #3786: {a1_wall:.2f} ms, KEEP #3822) | 3% gate <= {a1_wall*0.97:.2f} ms")
    emit()

    def run_price(label: str, spec_kw: dict, extra_cpu_x4_for_a1: float) -> None:
        r_pf = planner.predict(IdeaSpec(name=label, **spec_kw), mode="10t_par_fused")
        emit(fmt_row(label, r_pf["predicted"]["wall_ms"], "par_fused", base_wall, r_pf["predicted"]["overlap_penalty_ms"], r_pf["delta"]["cpu_ms"]))
        # Also price vs stack and A1
        sk = {k: v for k, v in spec_kw.items()}
        if "price_deltas" in sk:
            pd = dict(stk_kw["price_deltas"])
            pd.update(sk["price_deltas"])
            sk["price_deltas"] = pd
        else:
            sk["price_deltas"] = dict(stk_kw["price_deltas"])
        sk["impls"] = {**stk_kw["impls"], **sk.get("impls", {})}
        r_st = planner.predict(IdeaSpec(name=label, **sk), mode="10t_par_fused")
        emit(fmt_row("  └─ vs stack", r_st["predicted"]["wall_ms"], "stack", stk_wall, r_st["predicted"]["overlap_penalty_ms"], r_st["delta"]["cpu_ms"] - stk_res["delta"]["cpu_ms"]))
        w_a1, ov_a1 = a1_anchor(a1_wall, extra_cpu_x4_for_a1)
        emit(fmt_row("  └─ vs A1(#3786)", w_a1, "A1", a1_wall, ov_a1, extra_cpu_x4_for_a1))

    # ------------------------------------------------------------
    # W1: Reversed elimination order
    emit("=== W1: REVERSED (LEFT-END) ELIMINATION ORDER (Witnesses.lean quadratic_vs_const_put_bytes) ===")
    rev_step_ratio = w1["rev_steps"] / b["steps"]
    rev_put_b_ratio = w1["rev_put_bytes"] / b["tape_put_bytes"]
    emit(f"  Census: steps {b['steps']:,} -> {w1['rev_steps']:,} ({100*(rev_step_ratio-1):+.2f}%), puts {b['tape_puts']:,} -> {w1['rev_puts']:,}, put_bytes {b['tape_put_bytes']:,} -> {w1['rev_put_bytes']:,} ({100*(rev_put_b_ratio-1):+.2f}%), surv_bytes {b['surv_word_bytes']:,} -> {w1['rev_surv_word_bytes']:,}")
    d_w1_cpu = el_ms * (rev_step_ratio - 1.0)
    run_price("W1 rev-elim (step delta only)", {"count_deltas": {"steps": f"{rev_step_ratio:.6f}x"}}, d_w1_cpu)
    emit()

    # ------------------------------------------------------------
    # W2: Euclidean divmod contraction (q >= 2)
    emit("=== W2: EUCLIDEAN DIVMOD CONTRACTION (Witnesses.lean divmod_steps_lt_unit / copyPrev_repeat_eq) ===")
    dm_frac = w2["dm_unit_steps_saved"] / b["steps"]
    dm_puts_frac = w2["dm_puts_saved"] / b["tape_puts"]
    dm_bytes_frac = w2["dm_put_bytes_saved"] / b["tape_put_bytes"]
    emit(f"  Census: q>=2 batches={w2['dm_q_ge2_steps']:,}, unit_steps_saved={w2['dm_unit_steps_saved']:,} ({100*dm_frac:.2f}%), puts_saved={w2['dm_puts_saved']:,} ({100*dm_puts_frac:.2f}%), put_bytes_saved={w2['dm_put_bytes_saved']:,} ({100*dm_bytes_frac:.2f}%), max_q={w2['dm_max_q']}")
    dm_free_cpu = -el_ms * dm_frac
    run_price("W2 divmod (FREE q-check = 0 ns)", {"count_deltas": {"steps": f"{1.0 - dm_frac:.6f}x"}}, dm_free_cpu)
    # Paid: 1 division / branch check per strict step (~2 ns * 1.68M * 4 = 13.4 ms x4)
    dm_tax_x1_ms = (w2["dm_steps"] * 2.0) / 1e6
    run_price("W2 divmod (PAID +2 ns/divmod-step)", {"count_deltas": {"steps": f"{1.0 - dm_frac:.6f}x"}, "extra_ms_x1": dm_tax_x1_ms}, dm_free_cpu + dm_tax_x1_ms * 4.0)
    emit()

    # ------------------------------------------------------------
    # W3: MTF s=2 involution cancellation & {0,1,2} 2-register toggle
    emit("=== W3: MTF s=2 INVOLUTION CANCEL (Witnesses.lean mtfMove1_involution / mtf_toggle_preserves_tail) ===")
    s2_cancel_frac = w3["s2_moves_cancelled"] / max(1, w3["mtf_lits"])
    s2_share = w3["s2_count"] / max(1, w3["mtf_lits"])
    emit(f"  Census: mtf_lits={w3['mtf_lits']:,}, s=2={w3['s2_count']:,} ({100*s2_share:.2f}%), disjoint (2,2) pairs={w3['s2_disjoint_pairs']:,}, cancelled={w3['s2_moves_cancelled']:,} ({100*s2_cancel_frac:.2f}% of lits), le2_run_lits={w3['le2_run_lits']:,}, max_seg={w3['le2_max_seg']}, near16_pairs={w3['near16_pairs']:,}")
    # Note: branchless AVX2 MTF pays ~1.88 ns/run (~1.2 cyc shuffle share = ~30% of mtf_rle2).
    # Free ceiling: eliminating 100% of shuffle cost on cancelled (2,2) pairs (0.30 * mtf_ms * s2_cancel_frac)
    w3_free_cpu = -mtf_ms * 0.30 * s2_cancel_frac
    w3_free_mult = 1.0 - 0.30 * s2_cancel_frac
    run_price("W3 s=2 pair cancel (FREE guard = 0 ns)", {"price_deltas": {"mtf_rle2": f"{w3_free_mult:.6f}x"}}, w3_free_cpu)
    # Paid: pair guard branch misprediction tax (conservative 1.0 ns/lit on ~25% entropy -> +60 ms x4)
    w3_tax_x1_ms = (w3["mtf_lits"] * 0.50) / 1e6
    run_price("W3 s=2 pair cancel (PAID +0.5 ns/lit guard)", {"price_deltas": {"mtf_rle2": f"{w3_free_mult:.6f}x"}, "extra_ms_x1": w3_tax_x1_ms}, w3_free_cpu + w3_tax_x1_ms * 4.0)
    emit()

    # ------------------------------------------------------------
    # C2.3: w127 split elimination
    emit("=== C2.3: w127 SPLIT ELIMINATION (Pass1Induction.lean / SmallDec) ===")
    w127_frac = b["w127_splits"] / b["mtf_runs"]
    emit(f"  Census: mtf_runs={b['mtf_runs']:,}, max_runs={b['max_runs']:,}, w127_splits={b['w127_splits']:,} ({100*w127_frac:.2f}%)")
    c23_free_cpu = -p1_ms * w127_frac
    run_price("C2.3 w127 merge (FREE)", {"count_deltas": {"mtf_runs_all": f"{1.0 - w127_frac:.6f}x"}}, c23_free_cpu)
    emit()

    # ------------------------------------------------------------
    # W4: Periodic / short-orbit folding
    emit("=== W4: PERIODIC / SHORT-ORBIT FOLDING (Witnesses.lean walkOrbit_periodic_eq) ===")
    emit(f"  Census: open_multi_cyc={b['open_multi_cyc']}/233, non_open_multi_cyc={census['non_open_multi_cyc']}/198 -> 0.00% applicability on Wikidata!")
    emit(fmt_row("W4 periodic fold (0/431 blocks)", base_wall, "par_fused", base_wall, 0.0, 0.0))
    emit()

    # ------------------------------------------------------------
    # W5: Literal streaks & LZ32k copy_prev on pre-RLE1 output
    emit("=== W5: LZ32k copy_prev / LITERAL STREAKS (Witnesses.lean copyPrev_alt_eq) ===")
    lz_cov = w5["lz32k_copy_bytes"] / b["open_n"]
    emit(f"  Census: lit_rows={w5['lit_rows']:,} ({100*w5['lit_rows']/b['m']:.2f}% of m), inl={w5['inl_rows']:,}, long={w5['long_rows']:,} ({w5['long_bytes_spelled']:,} B)")
    emit(f"  Census: lit->lit transitions={w5['lit_to_lit_transitions']:,} ({100*w5['lit_to_lit_transitions']/b['m']:.2f}% of m)")
    emit(f"  Census: LZ32k (min_len=4) literals={w5['lz32k_literals']:,} ({100*w5['lz32k_literals']/b['open_n']:.2f}% of n), copies={w5['lz32k_copies']:,}, copy_bytes={w5['lz32k_copy_bytes']:,} ({100*lz_cov:.2f}% of n)")
    # Even if LZ32k magically eliminated 100% of chase_or_walk + spelling (ignoring acquisition!), compare vs F0 output write (14.26 ms x4):
    # Realistic: spelling part of spell_settle is ~76% (~176 ms x4 on par_fused); chase is 148 ms x4.
    # Remember decoder-floor + dead-ends: constructing LZ coordinates from bare L costs >> chase!
    # Price (a) FREE ceiling replacing 100% of Open's spelling (keeping L1 settle = 24% of spell_settle) with 0-cost copy_prev:
    sp_frac_saved = 0.76
    w5_spell_only_free = -ss_ms * sp_frac_saved
    run_price("W5 LZ32k spell-only (FREE parse=0, keep settle)", {"price_deltas": {"spell_settle": f"{1.0 - sp_frac_saved:.4f}x"}}, w5_spell_only_free)
    # Price (b) PAID LZ32k using existing 1-copy = 1.5 ns/copy + 0.03 ns/B memcpy + 2.0 ns/lit (AND still paying full chase? NO, assume parse costs 5.0 ns/B from Kempa/BWT-LZ literature wall):
    lz_parse_x1_ms = (w5["lz32k_copies"] * 1.5 + w5["lz32k_literals"] * 2.0 + w5["lz32k_copy_bytes"] * 0.03) / 1e6
    run_price("W5 LZ32k emit-only (NO parse, paid copy+lit)", {"price_deltas": {"spell_settle": f"{1.0 - sp_frac_saved:.4f}x"}, "extra_ms_x1": lz_parse_x1_ms}, w5_spell_only_free + lz_parse_x1_ms * 4.0)
    emit("  NOTE: emit-only excludes the BWT->LZ77 parse cost (constructing copy_prev coords from L+orig_ptr); cf. decoder-floor §LZ77 & dead-ends phi-copy (7.19% literals before resolution).")
    emit()

    # ------------------------------------------------------------
    # W6: Cycle-cover retained-set contraction (2-step lit-in/out indep set)
    emit("=== W6: CYCLE-COVER RETAINED SET (Witnesses.lean cycleCover_card_ge) ===")
    two_frac = w6["two_step_indep_lit"] / b["m"]
    emit(f"  Census: greedy 2-step lit-in/out indep={w6['two_step_indep_lit']:,} ({100*two_frac:.2f}% of m), max_W={w6['max_word_len_seen']:,}, sum_ceil(n/max_W)={w6['sum_ceil_n_over_maxw']:,}")
    w6_free_cpu = -(ch_ms + wr_ms) * two_frac
    w6_pct = 100.0 * two_frac
    run_price(f"W6 2-step -{w6_pct:.1f}% m (FREE ctor = 0 ns)", {"count_deltas": {"m": f"{1.0 - two_frac:.6f}x"}}, w6_free_cpu)
    # Paid: dead-ends row 28 post-A6c edge-chasing constructor = 96 ms x4 (24 ms x1)
    run_price(f"W6 2-step -{w6_pct:.1f}% m (PAID 96 ms x4 ctor)", {"count_deltas": {"m": f"{1.0 - two_frac:.6f}x"}, "extra_ms_x1": 24.0}, w6_free_cpu + 96.0)
    emit()

    # ------------------------------------------------------------
    # W7: Dead-tape elimination (68.7%) & distinct surviving word reuse
    emit("=== W7: DEAD-TAPE & DISTINCT WORD REUSE (C3.3 / dead-tape 65.8%!) ===")
    dead_frac = b["dead_tape_bytes"] / b["tape_put_bytes"]
    emit(f"  Census: puts={b['tape_puts']:,}, put_bytes={b['tape_put_bytes']:,}, surv_bytes={b['surv_word_bytes']:,}, dead={b['dead_tape_bytes']:,} ({100*dead_frac:.2f}%)")
    emit(f"  Census: distinct_nonlit_words={w7['distinct_nonlit_words']:,} ({w7['distinct_nonlit_bytes']:,} B), long_distinct={w7['long_distinct_words']:,} ({w7['long_unique_bytes']:,} B vs {w5['long_bytes_spelled']:,} B spelled)")
    # Free ceiling: delete tape-copy fraction (~18% of elimination, matching backward-obs B4)
    w7_free_cpu = -el_ms * 0.18
    run_price("W7 dead-tape (FREE 18% elim ceiling)", {"price_deltas": {"elimination": "0.82x"}}, w7_free_cpu)
    # Paid: SLP/DAG resolution during seal adds ~20 ns/surv_word (18.4 ms x4) or dead-ends rows 15-16
    run_price("W7 dead-tape (PAID SLP resolve = 18.4 ms x4)", {"price_deltas": {"elimination": "0.82x"}, "extra_ms_x1": 4.6}, w7_free_cpu + 18.4)
    emit()

    # ------------------------------------------------------------
    # W8: Clean-word RLE1 bypass & repeated-word CRC
    emit("=== W8: CLEAN-WORD RLE1 BYPASS (Witnesses.lean unrle_clean_eq) ===")
    cw_frac = w8["clean_surv_words"] / max(1, w8["total_surv_words"])
    ct_frac = w8["clean_tiles_8k"] / max(1, w8["total_tiles_8k"])
    emit(f"  Census: clean_surv_words={w8['clean_surv_words']:,}/{w8['total_surv_words']:,} ({100*cw_frac:.2f}%), clean_8k_tiles={w8['clean_tiles_8k']:,}/{w8['total_tiles_8k']:,} ({100*ct_frac:.2f}%)")
    emit("  Status: ALREADY SHIPPED in par_fused L1-tiled spell_settle (86.19% clean 8 KiB tiles); CRC32 combine floor = 14.7 ns/combine > 9.5 ns/LONG budget (dead-ends row 121).")
    emit()

    # ------------------------------------------------------------
    # W9: Forced trailing suffix rows (known histogram)
    emit("=== W9: HISTOGRAM FORCED SUFFIX (C1.1) ===")
    w9_frac = w9["forced_suffix_rows"] / b["open_n"]
    emit(f"  Census: forced_suffix_rows={w9['forced_suffix_rows']:,} / {b['open_n']:,} ({100*w9_frac:.5f}% of n)")
    w9_free_cpu = -mtf_ms * w9_frac
    run_price("W9 forced suffix (FREE)", {"price_deltas": {"mtf_rle2": f"{1.0 - w9_frac:.6f}x"}}, w9_free_cpu)
    emit()

    out_path = HERE / "results" / "price-witnesses.txt"
    out_path.write_text("\n".join(lines) + "\n")
    print(f"Wrote {out_path}")


if __name__ == "__main__":
    main()
