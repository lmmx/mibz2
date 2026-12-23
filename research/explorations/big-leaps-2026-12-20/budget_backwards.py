#!/usr/bin/env python3
"""Round 1: Run the mibz2 cost planner backwards from 83.88 ms (10 GB/s) and F1 (51.4 ms).

Reads the calibrated i9-10900K stage prices and floors (`research/cost-map/results/`),
the shared Open + non-Open corpus validation (`corpus-validation.json`, PR #3811),
and `research/cost-map/plan.py` (`CostPlanner`, `COMPOSITION_OVERLAP_ALPHA = 0.1641`).
Outputs exact JSON (`results/round1-budget.json`) and formatted tables for
`docs/journal/2026-12-20-big-leaps.md`.
"""
from __future__ import annotations

import csv
import json
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))
import plan  # noqa: E402

OUT_DIR = Path(__file__).resolve().parent / "results"
OUT_DIR.mkdir(parents=True, exist_ok=True)

BYTES_X4 = 838_800_784.0
TARGET_10GBS_MS = BYTES_X4 / 1e7  # 83.8800784 ms
TARGET_F1_SPAN_WHOLE_MS = 51.4    # from 2026-12-19-whole-span-representation.md (16.33 GB/s)
F1_SPAN_CPU_X4 = 122.6            # F1 span CPU x4 at w_cut=3, m*=14.06M
F1_SURROUND_CPU_X4 = 386.61       # fixed surround in #3762 (magic+huff+mtf+settle_l1+non_open+other)
ALPHA = plan.COMPOSITION_OVERLAP_ALPHA  # 0.1641
KAPPA_PLAN = 0.1040
KAPPA_3762 = 109.081 / 1081.27    # 0.100882

# Split of `spell_settle` (231.66 ms x4 in plan.py 10t_par_fused) into `spelling` and `settle_l1`:
# from 2026-12-19-whole-span-representation.md (#3762): settle_l1 = 79.69 ms (0.095 ns/B * 838.80M B).
SETTLE_L1_MS_X4 = 0.095 * BYTES_X4 / 1e6  # 79.686 ms

# Measured i9 parent baselines (Wikidata x4 = 838,800,784 B)
PARENTS = {
    "10t_par_fused_plan": {"wall_ms": 110.040, "kind": "plan.py raw"},
    "10t_par_fused_3762_D": {"wall_ms": 109.081, "kind": "i9 measured D (#3762/#3801)"},
    "10t_par_fused_3762_J": {"wall_ms": 109.460, "kind": "i9 measured J (#3762)"},
    "worker_kernel_stack_D": {"wall_ms": 101.130, "kind": "i9 measured D (#3772)"},
    "worker_kernel_stack_J": {"wall_ms": 102.130, "kind": "i9 measured J (#3772)"},
    "stack_split_flatq_D": {"wall_ms": 98.614, "kind": "i9 measured D (#3780)"},
    "a1_retained_ranks_D": {"wall_ms": 94.494, "kind": "i9 measured D (#3786)"},
    "a1_retained_ranks_J": {"wall_ms": 94.980, "kind": "i9 measured J (#3786)"},
}


def load_non_open_summary() -> dict[str, dict]:
    tsv = ROOT / "research" / "cost-map" / "results" / "all-corpora-blocks.tsv"
    summary: dict[str, dict] = {}
    agg = defaultdict(lambda: defaultdict(float))
    cnt = defaultdict(lambda: defaultdict(int))
    with tsv.open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            c = row["corpus"]
            is_open = row.get("is_open_10t", "0") == "1"
            key = "open" if is_open else "non_open"
            cnt[c][key] += 1
            agg[c]["n_total"] += float(row["n"] or 0)
            agg[c][f"n_{key}"] += float(row["n"] or 0)
            agg[c][f"syms_{key}"] += float(row["huff_syms"] or 0)
            agg[c][f"runs_{key}"] += float(row["mtf_runs"] or 0)
            if row.get("sf_wasted") == "1":
                cnt[c]["sf_wasted"] += 1
            if row.get("sf_entered") == "1":
                cnt[c]["sf_entered"] += 1
    for c in sorted(cnt):
        summary[c] = {
            "blocks_open": cnt[c]["open"],
            "blocks_non_open": cnt[c]["non_open"],
            "blocks_total": cnt[c]["open"] + cnt[c]["non_open"],
            "sf_entered": cnt[c]["sf_entered"],
            "sf_wasted": cnt[c]["sf_wasted"],
            "n_total": int(agg[c]["n_total"]),
            "n_open": int(agg[c]["n_open"]),
            "n_non_open": int(agg[c]["n_non_open"]),
            "non_open_byte_pct": 100.0 * agg[c]["n_non_open"] / max(agg[c]["n_total"], 1.0),
            "syms_non_open": int(agg[c]["syms_non_open"]),
            "runs_non_open": int(agg[c]["runs_non_open"]),
        }
    return summary


def main() -> None:
    pl = plan.CostPlanner("default")
    base = pl.predict(plan.IdeaSpec(name="base"), mode="10t_par_fused")
    floors_doc = pl.floors_doc
    fl_by_stage = {x["stage"]: x for x in floors_doc["headroom"]}

    st = base["stages"]
    # Build canonical 13-entry stage table for 10t_par_fused (CPU x4 ms).
    rows = [
        ("magic_scan", "out_byte", pl.c4["out_bytes_all"], st["magic_scan"]["base_ms"], st["magic_scan"]["base_ms"], "surround"),
        ("huffman_scan", "huff_sym", pl.c4["huff_syms_all"], st["huffman_scan"]["base_ms"], fl_by_stage["huffman_scan"]["floor_10t_cpu_ms"], "surround"),
        ("mtf_rle2", "mtf_run", pl.c4["mtf_runs_all"], st["mtf_rle2"]["base_ms"], fl_by_stage["mtf_rle2"]["floor_10t_cpu_ms"], "surround"),
        ("pass1", "mtf_run", pl.c4["mtf_runs_all"], st["pass1"]["base_ms"], fl_by_stage["pass1"]["floor_10t_cpu_ms"], "span_ctor"),
        ("elim_construct", "strip", pl.c4["strips"], st["elim_construct"]["base_ms"], fl_by_stage["elim_construct"]["floor_10t_cpu_ms"], "span_ctor"),
        ("elimination", "step", pl.c4["steps"], st["elimination"]["base_ms"], fl_by_stage["elimination"]["floor_10t_cpu_ms"], "span_ctor"),
        ("elim_seal", "band", pl.c4["bands"], st["elim_seal"]["base_ms"], fl_by_stage["elim_seal"]["floor_10t_cpu_ms"], "span_ctor"),
        ("wiring", "row", pl.c4["m"], st["wiring"]["base_ms"], fl_by_stage["wiring"]["floor_10t_cpu_ms"], "span_ctor"),
        ("chase_or_walk", "row", pl.c4["m"], st["chase_or_walk"]["base_ms"], fl_by_stage["chase_or_walk"]["floor_10t_cpu_ms"], "span_cons"),
        ("spelling", "row", pl.c4["m"], st["spell_settle"]["base_ms"] - SETTLE_L1_MS_X4, fl_by_stage["spell_settle_bundle"]["floor_10t_cpu_ms"] - 37.55, "span_cons"),
        ("settle_l1", "out_byte", BYTES_X4, SETTLE_L1_MS_X4, 37.55, "surround"),
        ("non_open", "out_byte", BYTES_X4, st["fallback_bwt"]["base_ms"] + st["rle1"]["base_ms"] + st["crc"]["base_ms"], st["fallback_bwt"]["base_ms"] + st["rle1"]["base_ms"] + st["crc"]["base_ms"], "surround"),
        ("other_overhead", "out_byte", BYTES_X4, st["other_overhead"]["base_ms"], st["other_overhead"]["base_ms"], "surround"),
    ]
    total_cpu_x4 = sum(r[3] for r in rows)
    total_f3_cpu_x4 = sum(r[4] for r in rows)
    assert abs(total_cpu_x4 - base["baseline"]["total_cpu_ms"]) < 1e-6

    # Backwards CPU budgets (at kappa_plan = 0.1040, AND adjusted for alpha=0.1641 overlap).
    base_wall = base["baseline"]["wall_ms"]  # 110.040 ms
    def req_gross_cpu(target_wall: float, parent_wall: float = base_wall, kappa: float = KAPPA_PLAN, alpha: float = ALPHA) -> dict:
        net_cut = parent_wall - target_wall
        gross_cut = net_cut / (1.0 - alpha)
        gross_cpu = gross_cut / kappa
        naive_cpu = net_cut / kappa
        return {
            "target_wall_ms": target_wall,
            "parent_wall_ms": parent_wall,
            "net_wall_cut_ms": net_cut,
            "gross_wall_cut_ms": gross_cut,
            "naive_cpu_cut_x4_ms": naive_cpu,
            "gross_cpu_cut_x4_ms": gross_cpu,
            "target_cpu_x4_no_ov_ms": parent_wall / kappa - naive_cpu,
            "target_cpu_x4_with_ov_ms": total_cpu_x4 - gross_cpu,
        }

    # F1 hard primitive breakdown across span (from 2026-12-19-whole-span-representation.md, m*=14.06M, w_cut=3)
    # 4 * [ r*0.41ns + K(3)*2.66ns + (n-m)*0.18*0.017 + 0 + m*0.555ns + m*0.38ns + n*0.017ns ]
    r_x4 = 4.0 * 15_141_602.0
    m_f1_x4 = 4.0 * 14_060_000.0
    k3_x4 = 4.0 * 2_690_000.0
    n_x4 = 4.0 * 209_697_662.0
    f1_span_parts = {
        "pass1": r_x4 * 0.41 / 1e6,
        "elim_construct": 0.0,
        "elimination": (k3_x4 * 2.66 + (n_x4 - m_f1_x4) * 0.18 * 0.017) / 1e6,
        "elim_seal": 0.0,
        "wiring": 0.0,
        "chase_or_walk": m_f1_x4 * 0.555 / 1e6,
        "spelling": (m_f1_x4 * 0.38 + n_x4 * 0.017) / 1e6,
    }
    f1_span_sum = sum(f1_span_parts.values())
    f1_everywhere_cpu = TARGET_F1_SPAN_WHOLE_MS / KAPPA_PLAN  # 494.23 ms
    f1_surround_budget = f1_everywhere_cpu - f1_span_sum      # 371.6 ms (vs 386.61 ms in #3762)
    f1_plus_f3_surround_cpu = (
        10.0  # magic_scan
        + fl_by_stage["huffman_scan"]["floor_10t_cpu_ms"]
        + fl_by_stage["mtf_rle2"]["floor_10t_cpu_ms"]
        + 37.55  # settle_l1 floor
        + 0.40   # non_open
        + 12.80  # other_overhead
        + f1_span_sum
    )

    # 10% Big-Leap gates
    gates = {}
    for k, v in PARENTS.items():
        w = v["wall_ms"]
        net = 0.10 * w
        gross = net / (1.0 - ALPHA)
        gross_cpu = gross / (KAPPA_3762 if "3762" in k or "stack" in k or "a1_" in k else KAPPA_PLAN)
        gates[k] = {
            **v,
            "gate_wall_ms": w * 0.90,
            "net_wall_cut_ms": net,
            "gross_wall_cut_ms": gross,
            "gross_cpu_cut_x4_ms": gross_cpu,
        }

    # Build stage-by-stage backwards budget table
    # (a) 83.88 ms proportional share (ratio = 806.54 / 1058.08 = 0.7623)
    b1_cpu = TARGET_10GBS_MS / KAPPA_PLAN
    b1_scale = b1_cpu / total_cpu_x4
    # (b) 83.88 ms headroom-weighted share (using fraction of F3 headroom needed)
    f3_hr_total = sum(max(r[3] - r[4], 0.0) for r in rows)
    b1_cut_no_ov = total_cpu_x4 - b1_cpu
    b1_hr_frac = b1_cut_no_ov / f3_hr_total
    b1_cut_with_ov = b1_cut_no_ov / (1.0 - ALPHA)
    b1_hr_frac_ov = b1_cut_with_ov / f3_hr_total

    # (c) F1-everywhere proportional share (494.23 ms total)
    f1_scale = f1_everywhere_cpu / total_cpu_x4

    stage_table = []
    for name, unit, cnt, cur_ms, f3_ms, grp in rows:
        cur_ns = cur_ms * 1e6 / cnt
        f3_ns = f3_ms * 1e6 / cnt
        prop_10gbs = cur_ms * b1_scale
        hr = max(cur_ms - f3_ms, 0.0)
        hr_10gbs = cur_ms - hr * b1_hr_frac
        hr_10gbs_ov = cur_ms - hr * b1_hr_frac_ov
        f1_ms = f1_span_parts[name] if name in f1_span_parts else cur_ms * (f1_surround_budget / (total_cpu_x4 - sum(r[3] for r in rows if r[0] in f1_span_parts)))
        stage_table.append({
            "stage": name,
            "group": grp,
            "unit": unit,
            "count_x4": cnt,
            "cur_ms_x4": cur_ms,
            "cur_share_pct": 100.0 * cur_ms / total_cpu_x4,
            "cur_ns_per_unit": cur_ns,
            "f3_ms_x4": f3_ms,
            "f3_ns_per_unit": f3_ns,
            "f3_headroom_ms": hr,
            "b10_prop_ms_x4": prop_10gbs,
            "b10_prop_ns_per_unit": prop_10gbs * 1e6 / cnt,
            "b10_hr_ms_x4": hr_10gbs,
            "b10_hr_ov_ms_x4": hr_10gbs_ov,
            "b10_hr_ov_ns_per_unit": hr_10gbs_ov * 1e6 / cnt,
            "f1_target_ms_x4": f1_ms,
            "f1_target_ns_per_unit": f1_ms * 1e6 / cnt,
            "f1_gap_factor": (cur_ms / f1_ms) if f1_ms > 0 else None,
            "f1_share_pct_at_cur_ms": 100.0 * cur_ms / f1_everywhere_cpu,
        })

    # Cluster rollups
    clusters = {
        "A_frontend_serial": ["huffman_scan", "mtf_rle2"],
        "B_constructor_5pass": ["pass1", "elim_construct", "elimination", "elim_seal", "wiring"],
        "C_consumer_settle": ["chase_or_walk", "spelling", "settle_l1"],
        "D_fixed_misc": ["magic_scan", "non_open", "other_overhead"],
    }
    cluster_summary = {}
    for ck, members in clusters.items():
        ms_cur = sum(r["cur_ms_x4"] for r in stage_table if r["stage"] in members)
        ms_f3 = sum(r["f3_ms_x4"] for r in stage_table if r["stage"] in members)
        ms_f1 = sum(r["f1_target_ms_x4"] for r in stage_table if r["stage"] in members)
        cluster_summary[ck] = {
            "stages": members,
            "cur_ms_x4": ms_cur,
            "cur_pct": 100.0 * ms_cur / total_cpu_x4,
            "f3_ms_x4": ms_f3,
            "f1_ms_x4": ms_f1,
            "gap_vs_f1_x": ms_cur / max(ms_f1, 1e-9),
            "pct_of_f1_budget_if_unchanged": 100.0 * ms_cur / f1_everywhere_cpu,
        }

    non_open = load_non_open_summary()

    out = {
        "bytes_x4": BYTES_X4,
        "alpha": ALPHA,
        "kappa_plan": KAPPA_PLAN,
        "kappa_3762": KAPPA_3762,
        "base_10t_par_fused_wall_ms": base_wall,
        "base_10t_par_fused_cpu_x4_ms": total_cpu_x4,
        "f3_total_cpu_x4_ms": total_f3_cpu_x4,
        "f3_headroom_cpu_x4_ms": f3_hr_total,
        "b10_hr_frac_no_ov": b1_hr_frac,
        "b10_hr_frac_with_ov": b1_hr_frac_ov,
        "f1_span_parts_ms_x4": f1_span_parts,
        "f1_span_sum_ms_x4": f1_span_sum,
        "f1_everywhere_cpu_x4_ms": f1_everywhere_cpu,
        "f1_plus_f3_surround_cpu_x4_ms": f1_plus_f3_surround_cpu,
        "f1_plus_f3_surround_wall_ms": f1_plus_f3_surround_cpu * KAPPA_PLAN,
        "budget_83_88_from_par_fused": req_gross_cpu(TARGET_10GBS_MS, base_wall, KAPPA_PLAN, ALPHA),
        "budget_83_88_from_3762": req_gross_cpu(TARGET_10GBS_MS, 109.081, KAPPA_3762, ALPHA),
        "budget_83_88_from_stack": req_gross_cpu(TARGET_10GBS_MS, 101.130, KAPPA_3762, ALPHA),
        "budget_83_88_from_a1": req_gross_cpu(TARGET_10GBS_MS, 94.494, KAPPA_3762, ALPHA),
        "budget_f1_from_par_fused": req_gross_cpu(TARGET_F1_SPAN_WHOLE_MS, base_wall, KAPPA_PLAN, ALPHA),
        "gates_10pct": gates,
        "stage_table": stage_table,
        "clusters": cluster_summary,
        "non_open_corpora": non_open,
    }
    (OUT_DIR / "round1-budget.json").write_text(json.dumps(out, indent=2) + "\n")

    print("=== ROUND 1 BACKWARDS BUDGET (i9-10900K, Wikidata x4 = 838.80 MB) ===")
    print(f"Base 10t_par_fused (plan.py): {base_wall:.2f} ms ({BYTES_X4/base_wall/1e6:.2f} GB/s), CPU x4 = {total_cpu_x4:.2f} ms")
    print(f"F3 total CPU x4: {total_f3_cpu_x4:.2f} ms (headroom = {f3_hr_total:.2f} ms)")
    print(f"83.88 ms needs {b1_cpu:.2f} ms CPU (no ov): {100*b1_hr_frac:.1f}% of F3 headroom | WITH alpha={ALPHA}: {100*b1_hr_frac_ov:.1f}% of F3 headroom!")
    print(f"F1 span sum (x4): {f1_span_sum:.2f} ms | F1+F3-surround: {f1_plus_f3_surround_cpu:.2f} ms ({f1_plus_f3_surround_cpu*KAPPA_PLAN:.2f} ms = {BYTES_X4/(f1_plus_f3_surround_cpu*KAPPA_PLAN)/1e6:.2f} GB/s)")
    print()
    print(f"{'Stage':16s} {'Cur ms':>7s} {'%':>5s} {'Cur ns':>7s} {'F3 ms':>6s} {'F3 ns':>6s} {'83.88(hr+ov)':>12s} {'F1 ms':>7s} {'F1 gap':>7s} {'% of F1':>7s}")
    for r in stage_table:
        gap = f"{r['f1_gap_factor']:.2f}x" if r["f1_gap_factor"] else "inf"
        print(
            f"{r['stage']:16s} {r['cur_ms_x4']:7.2f} {r['cur_share_pct']:5.1f} {r['cur_ns_per_unit']:7.3f} "
            f"{r['f3_ms_x4']:6.2f} {r['f3_ns_per_unit']:6.3f} {r['b10_hr_ov_ms_x4']:12.2f} "
            f"{r['f1_target_ms_x4']:7.2f} {gap:>7s} {r['f1_share_pct_at_cur_ms']:6.1f}%"
        )
    print()
    print("=== CLUSTERS ===")
    for ck, cv in cluster_summary.items():
        print(f"  {ck:22s}: cur={cv['cur_ms_x4']:6.2f} ms ({cv['cur_pct']:4.1f}%) | F3={cv['f3_ms_x4']:6.2f} | F1={cv['f1_ms_x4']:6.2f} ({cv['gap_vs_f1_x']:4.2f}x) | unchanged={cv['pct_of_f1_budget_if_unchanged']:4.1f}% of F1")
    print()
    print("=== 10% BIG-LEAP GATES ===")
    for k, g in gates.items():
        print(f"  {k:24s}: parent={g['wall_ms']:7.3f} ms -> gate<={g['gate_wall_ms']:6.3f} ms (gross CPU cut >= {g['gross_cpu_cut_x4_ms']:6.1f} ms x4)")
    print()
    print("=== NON-OPEN CORPORA (PR #3811 all-corpora-blocks.tsv) ===")
    for c, d in non_open.items():
        print(f"  {c:10s}: open={d['blocks_open']:3d} non_open={d['blocks_non_open']:3d} non_open_bytes={d['non_open_byte_pct']:7.4f}% sf_wasted={d['sf_wasted']}")


if __name__ == "__main__":
    main()
