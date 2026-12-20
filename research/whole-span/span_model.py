#!/usr/bin/env python3
"""Whole-span permutation representation cost model, primitive-price floors,
and co-designed family pricing across all 233 Open Wikidata blocks.

Anchored directly to:
  - research/cost-map/results/i9-prices.json  (atlas_primitives & #3759 stage counters)
  - research/cost-map/results/block-costs.tsv (233-block Lean-verified counts)
  - research/distillate/results/footprint-233.tsv (per-block L1/L2 miss rates)
  - origin/evidence bench-par-fused-i9 (run-20261219T211146Z, PR #3762: 109.08 ms whole decode)
  - research/whole-span/results/*.tsv (exact 233-block census outputs)
"""
from __future__ import annotations

import csv
import json
import math
import subprocess
import tarfile
import io
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
WS = Path(__file__).resolve().parent
RES = WS / "results"

OUT_BYTES_X4 = 838_800_784.0
OUT_BYTES_X1 = 209_700_196.0


def load_tsv(path: Path) -> list[dict[str, float]]:
    with path.open() as f:
        return [{k: float(v) for k, v in r.items()} for r in csv.DictReader(f, delimiter="\t")]


def load_par_fused_measured() -> dict[str, Any]:
    """Load exact measured 10t_par_fused numbers from origin/evidence (PR #3762)."""
    raw = subprocess.check_output(
        ["git", "show", "origin/evidence:par-fused-i9/run-20261219T211146Z.tar.gz"],
        cwd=ROOT,
    )
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        pc = json.loads(tf.extractfile("run-20261219T211146Z/plan_comparison.json").read().decode())
    d = pc["plan_comparison"]["default"]
    st = {r["stage"]: r["meas_ms"] for r in d["stage_residuals"]}
    return {
        "wall_ms": d["measured"]["wall_ms"],
        "gb_s": d["measured"]["gb_s"],
        "eff": d["measured"]["eff_factor"],
        "kappa": d["measured"]["kappa_worker"],
        "stages_x4_ms": st,
        "total_cpu_x4_ms": sum(st.values()),
    }


def main() -> None:
    i9_doc = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())
    ap = i9_doc["atlas_primitives"]
    c1 = i9_doc["counts_x1"]
    pf = load_par_fused_measured()

    # Load 233-block data
    blocks = [r for r in load_tsv(ROOT / "research/cost-map/results/block-costs.tsv") if r["is_open"] == 1.0]
    assert len(blocks) == 233
    psi_rows = load_tsv(RES / "runs-and-psi-k-233.tsv")
    mv_rows = load_tsv(RES / "move-structure-233.tsv")
    rn_rows = load_tsv(RES / "run-network-233.tsv")
    el_rows = load_tsv(RES / "elim-orders-233.tsv")
    ly_rows = load_tsv(RES / "consumer-layouts-233.tsv")
    hist_rows = load_tsv(RES / "run-width-hist-233.tsv")
    lim_rows = load_tsv(ROOT / "research/atlas-pricing/results/limit-sweep-233.tsv")

    # Footprint L1/L2 misses (same anchor as calibrate.py)
    fp_by_blk: dict[int, dict[str, float]] = {}
    with (ROOT / "research/distillate/results/footprint-233.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if r["stage"] == "chase":
                fp_by_blk[int(r["block"])] = {
                    "miss32": float(r["miss@32KiB"]),
                    "miss256": float(r["miss@256KiB"]),
                }

    def p10(name: str) -> float:
        return float(ap[name]["ns_10t"])

    def p1(name: str) -> float:
        return float(ap[name]["ns_1t"])

    # Exact 1x totals across 233 Open blocks
    n = sum(b["n"] for b in blocks)
    m = sum(b["m"] for b in blocks)
    rem = n - m
    records = sum(r["records"] for r in psi_rows)
    r_max = sum(r["r"] for r in psi_rows)
    thin_runs = sum(r["thin_runs"] for r in psi_rows)
    thick_runs = sum(r["thick_runs"] for r in psi_rows)
    strips = sum(b["strips"] for b in blocks)
    steps = sum(b["steps"] for b in blocks)
    puts = sum(b["puts"] for b in blocks)
    put_bytes = sum(b["put_bytes"] for b in blocks)
    bands = sum(b["bands"] for b in blocks)
    bands_long = sum(b["bands_long"] for b in blocks)
    long_spells = sum(b["long_spells"] for b in blocks)
    evac_codes = sum(b["evac_codes"] for b in blocks)
    long_bytes = sum(r["long_bytes"] for r in psi_rows)

    # Lean conservation checks (exact 0 residual)
    assert int(sum(b["spelled_len"] for b in blocks)) == int(n)
    assert int(sum(b["tour_len"] for b in blocks)) == int(m)
    assert int(sum(b["removed_sum"] for b in blocks)) == int(n)
    assert int(sum(b["bot_wins"] + b["top_wins"] + b["equal"] + b["self_close"] for b in blocks)) == int(steps)
    assert int(sum(b["init_nodes"] - b["final_nodes"] for b in blocks)) == int(sum(b["equal"] + b["self_close"] for b in blocks))

    # =========================================================================
    # PART 1: UNIFIED PERMUTATION SPAN COST MODEL & 10t_par_fused REPRODUCTION
    # =========================================================================
    st_pf = pf["stages_x4_ms"]
    settle_l1_x4_ms = (4.0 * n * p10("settle_l1_byte")) / 1e6  # 79.69 ms
    spelling_pf_meas_x4 = st_pf["spell_settle"] - settle_l1_x4_ms  # 162.02 ms

    meas_span_stages_x4 = {
        "pass1": st_pf["pass1"],
        "induction": st_pf["induction"],
        "wiring": st_pf["wiring"],
        "chase_or_walk": st_pf["chase_or_walk"],
        "spelling": spelling_pf_meas_x4,
    }
    meas_span_x4 = sum(meas_span_stages_x4.values())
    surround_x4 = pf["total_cpu_x4_ms"] - meas_span_x4

    # Express today's Open in the 4-term unified span functional (1x ms, then x4):
    hops_l3 = sum(b["m"] * fp_by_blk[int(b["block"])]["miss256"] for b in blocks)
    hops_l2 = sum(b["m"] * (fp_by_blk[int(b["block"])]["miss32"] - fp_by_blk[int(b["block"])]["miss256"]) for b in blocks)
    hops_l1 = m - hops_l2 - hops_l3

    c_in_pass1_1x = (thin_runs * p10("pass1_thin_run") + strips * p10("pass1_thick_strip") + n * p10("pass1_out_zero_byte")) / 1e6
    c_in_wire_1x = (m * p10("wire_row") + bands * p10("wire_band")) / 1e6
    c_in_1x = c_in_pass1_1x + c_in_wire_1x

    c_elim_1x = (
        strips * p10("elim_construct_strip")
        + steps * p10("elim_step_l2_prod")
        + puts * p10("put_inline_le16")
        + put_bytes * p10("put_byte")
        + bands * p10("elim_seal_band")
        + bands_long * p10("elim_seal_long_band")
    ) / 1e6

    c_hop_1x = (
        hops_l1 * p10("rand_hop_mlp_open_l1")
        + hops_l2 * p10("rand_hop_mlp_open_l2")
        + hops_l3 * p10("rand_hop_mlp_open_l3")
    ) / 1e6

    c_emit_1x = (
        m * p10("word_copy_le16")
        + long_spells * p10("word_copy_long_exit")
    ) / 1e6

    paper_span_1x = c_in_1x + c_elim_1x + c_hop_1x + c_emit_1x
    paper_span_x4 = 4.0 * paper_span_1x

    # 10-core saturation scale factor between 8-worker 10t_stream primitives and 10-core saturated 10t_par_fused
    s10c = meas_span_x4 / paper_span_x4

    print("=" * 88)
    print("PART 1: UNIFIED PERMUTATION SPAN MODEL vs MEASURED 10t_par_fused (PR #3762: 109.08 ms)")
    print("=" * 88)
    print(f"233 Open blocks (1x): n={n:,.0f}, m={m:,.0f} ({m/n:.2%}), removed={rem:,.0f} ({rem/n:.2%}), r={r_max:,.0f} ({r_max/n:.2%})")
    print(f"Measured 10t_par_fused whole decode: {pf['wall_ms']:.2f} ms ({pf['gb_s']:.2f} GB/s), active CPU={pf['total_cpu_x4_ms']:.2f} ms, eff={pf['eff']:.4f}")
    print(f"  Fixed surround (magic+huff+mtf+settle_l1+fallback+ovh): {surround_x4:.2f} ms CPU ({surround_x4*pf['kappa']:.2f} ms wall)")
    print(f"  Measured permutation span (pass1+ind+wire+chase+spell): {meas_span_x4:.2f} ms CPU ({meas_span_x4*pf['kappa']:.2f} ms wall, {meas_span_x4/pf['total_cpu_x4_ms']:.1%} of CPU)")
    print()
    print(f"{'Span term / stage':28s} | {'Paper 10t_str x4':>16s} | {'Scaled x1.047':>13s} | {'Meas 10t_pf x4':>14s} | {'Raw ratio':>9s}")
    print("-" * 88)
    for label, p_x4, m_x4 in [
        ("C_in: pass1", 4 * c_in_pass1_1x, meas_span_stages_x4["pass1"]),
        ("C_in: wiring", 4 * c_in_wire_1x, meas_span_stages_x4["wiring"]),
        ("C_elim: induction (n-m rem)", 4 * c_elim_1x, meas_span_stages_x4["induction"]),
        ("C_hop: chase (H = m)", 4 * c_hop_1x, meas_span_stages_x4["chase_or_walk"]),
        ("C_emit: spelling (L = n)", 4 * c_emit_1x, meas_span_stages_x4["spelling"]),
    ]:
        print(f"{label:28s} | {p_x4:14.2f} ms | {p_x4*s10c:11.2f} ms | {m_x4:12.2f} ms | {p_x4/m_x4:8.3f}x")
    print("-" * 88)
    print(f"{'TOTAL PERMUTATION SPAN':28s} | {paper_span_x4:14.2f} ms | {paper_span_x4*s10c:11.2f} ms | {meas_span_x4:12.2f} ms | {paper_span_x4/meas_span_x4:8.3f}x")
    print(f"  Construction per removed row: pure elim = {c_elim_1x*1e6/rem:.3f} ns/rem; full ctor (p1+ind+wire) = {(c_in_1x+c_elim_1x)*1e6/rem:.3f} ns/rem (10t_str), {(meas_span_stages_x4['pass1']+meas_span_stages_x4['induction']+meas_span_stages_x4['wiring'])*1e6/(4*rem):.3f} ns/rem (10t_pf)")
    print(f"  Consumer per kept hop (m):    chase = {meas_span_stages_x4['chase_or_walk']*1e6/(4*m):.3f} ns/hop, spell = {meas_span_stages_x4['spelling']*1e6/(4*m):.3f} ns/hop (total {(meas_span_stages_x4['chase_or_walk']+meas_span_stages_x4['spelling'])*1e6/(4*m):.3f} ns/hop)")

    # Exact memory pass ledger (1x Wikidata = 209.70 MB)
    mem_passes_mb = {
        "records_read": records * 2 / 1e6,
        "out_zero_write_unpooled": n / 1e6,
        "outq_write": m * 2 / 1e6,
        "strips_write_read": strips * 12 * 2 / 1e6,
        "iet_arena_tape_rw": (1_802_974 * 16 * 2 + put_bytes * 2) / 1e6,
        "outq_read": m * 2 / 1e6,
        "bands_write_read": bands * 8 * 2 / 1e6,
        "links_write": m * 4 / 1e6,
        "links_random_read": m * 4 / 1e6,
        "tour_codes_write": m * 2 / 1e6,
        "tour_evac_copy": evac_codes * 2 * 2 / 1e6,
        "tour_codes_read": m * 2 / 1e6,
        "long_tape_read": long_bytes / 1e6,
        "output_write": n / 1e6,
    }
    tot_mem_unpooled_mb = sum(mem_passes_mb.values())
    tot_mem_mb = tot_mem_unpooled_mb - mem_passes_mb["out_zero_write_unpooled"]
    print(f"  Total span memory traffic (1x): {tot_mem_mb:.1f} MB ({tot_mem_mb / (n/1e6):.2f}x n) recycled 10t_par_fused; {tot_mem_unpooled_mb:.1f} MB ({tot_mem_unpooled_mb / (n/1e6):.2f}x n) unpooled 1T")

    # =========================================================================
    # PART 2: PRIMITIVE-PRICE FLOORS & ANALYTICAL MINIMISATION OVER m
    # =========================================================================
    # Build exact greedy run-width Pareto curve: eliminate widest runs first!
    hist_desc = sorted(hist_rows, key=lambda r: -r["width"])

    # Helper: L1/L2/L3 cache-calibrated hop latency as function of m (4B/row working set)
    # Calibrated to exact 8-lane set-associative curve from limit-sweep-233.tsv:
    #   m=17.06M -> l1=0.821, l2=0.173; m=26.57M -> l1=0.870, l2=0.320; m=41.57M -> l1=0.921, l2=0.494
    # Plus exact boundary: when W = 4*m/233 <= 32 KiB (m <= 1.91M), L1 hit (l2=0, l1=0.0625);
    # when W <= 256 KiB (m <= 15.27M), fits in L2 (l2 ~ 0.0625 compulsory).
    def hop_ns_bwt_order(m_val: float, base_10t_scale: float = 1.0) -> float:
        w_kib = (4.0 * m_val / 233.0) / 1024.0
        # Smoothly anchored to measured Open 8-lane hop price (1.390 ns at m=26.57M, W=445 KiB)
        # using exact set-associative raw ratio anchored at R0 (l1=0.8705, l2=0.3204 -> raw 2.244 -> actual 1.390)
        p_l1, p_l2, p_l3 = p10("rand_hop_mlp_open_l1"), p10("rand_hop_mlp_open_l2"), p10("rand_hop_mlp_open_l3")
        raw_r0 = (1 - 0.8705) * p_l1 + (0.8705 - 0.3204) * p_l2 + 0.3204 * p_l3
        if w_kib <= 32.0:
            l1m, l2m = 0.0625, 0.0
        elif w_kib <= 256.0:
            # Interpolate L1 miss from 0.0625@32K to 0.80@256K; L2 compulsory 0.0625 -> 0.14@256K
            t = (w_kib - 32.0) / (256.0 - 32.0)
            l1m = 0.0625 + t * (0.80 - 0.0625)
            l2m = 0.0625 + t * (0.14 - 0.0625)
        else:
            # Interpolate/extrapolate smoothly through limit-sweep points (286K: 0.821/0.173, 445K: 0.870/0.320, 697K: 0.921/0.494)
            t = math.log(w_kib / 256.0) / math.log(445.0 / 256.0)
            l1m = min(0.98, 0.80 + 0.0705 * t)
            l2m = min(0.95, 0.14 + 0.1804 * t)
        raw = max(0.0, 1.0 - l1m) * p_l1 + max(0.0, l1m - l2m) * p_l2 + l2m * p_l3
        return 1.390273 * (raw / raw_r0) * base_10t_scale

    # Floor F0: Silicon I/O-only (0 ns computation, read records + write output)
    f0_x4 = 4.0 * (records * 2 * p10("seq_read_l1l2_byte") + n * p10("word_copy_chunk32_byte")) / 1e6

    # Evaluate Floors F1, F2-R8, F2-BWT over the exact greedy run-width threshold w_cut = 0..1024
    # At threshold w_cut, all runs with w > w_cut are eliminated (K runs, rem_rows removed)
    # and all runs with w <= w_cut are kept (m_kept rows).
    def eval_floor_curve(
        c_run_scan: float,
        c_strip_elim: float,
        c_hop_fn,
        c_emit_word: float,
        c_emit_byte: float,
        c_wire_row: float,
    ) -> dict[str, Any]:
        best = None
        # Add endpoint m=n (K=0, no elimination)
        candidates_m = [(0.0, n, 1000000)]
        cum_runs = 0.0
        cum_rows = 0.0
        for hr in hist_desc:
            cum_runs += hr["runs"]
            cum_rows += hr["rows"]
            candidates_m.append((cum_runs, max(233.0, n - cum_rows), int(hr["width"])))

        for k_strips, m_val, w_cut in candidates_m:
            rem_val = n - m_val
            scan_1x = (r_max * c_run_scan) / 1e6
            elim_1x = (k_strips * c_strip_elim + rem_val * 0.18 * p10("word_copy_chunk32_byte")) / 1e6
            wire_1x = (m_val * c_wire_row) / 1e6
            hop_1x = (m_val * c_hop_fn(m_val)) / 1e6
            # Output bytes: m_val dispatches + n bytes copied (for short words <=16B, dispatch covers copy;
            # bulk copy applies to excess bytes (n - m_val) or full n at AVX2 chunk rate)
            emit_1x = (m_val * c_emit_word + n * c_emit_byte) / 1e6
            tot_x4 = 4.0 * (scan_1x + elim_1x + wire_1x + hop_1x + emit_1x)
            if best is None or tot_x4 < best["span_x4_ms"]:
                best = {
                    "span_x4_ms": tot_x4,
                    "w_cut": w_cut,
                    "m_opt": m_val,
                    "k_strips": k_strips,
                    "scan_x4": 4 * scan_1x,
                    "elim_x4": 4 * elim_1x,
                    "wire_x4": 4 * wire_1x,
                    "hop_x4": 4 * hop_1x,
                    "emit_x4": 4 * emit_1x,
                }
        return best

    # F1: Hard Silicon Primitive Floor (10 cores @ 4.881 GHz, free R8 L1 hops, 1-step/strip hard floor, zero wiring)
    #   c_run_scan = 2.0 cyc = 0.410 ns; c_strip_elim = 13 cyc = 2.663 ns (V6 hard RThroughput, 1 step/strip);
    #   c_hop = 2.71 cyc = 0.555 ns (Skylake port-6 floor, free R8); c_emit_word = 1.85 cyc = 0.379 ns;
    #   c_emit_byte = 0.017 ns/B (AVX2 32B copy); c_wire_row = 0.0
    f1_hard = eval_floor_curve(
        c_run_scan=2.0 / 4.881,
        c_strip_elim=13.0 / 4.881,
        c_hop_fn=lambda mv: 2.71 / 4.881,
        c_emit_word=1.85 / 4.881,
        c_emit_byte=p10("word_copy_chunk32_byte"),
        c_wire_row=0.0,
    )

    # F2a: Plausible Co-Designed Floor WITH Free R8 L1 Hops (calibrated i9 primitives, 4x-cheaper-than-Open strip engine = 15 ns/strip)
    #   c_run_scan = 0.86 ns (pass1_thin_run, zero out-zero); c_strip_elim = 15.0 ns (1/4 Open's 62 ns);
    #   c_hop = 0.67 ns (L1 8-lane MLP); c_emit_word = 0.52 ns; c_emit_byte = 0.017 ns/B; c_wire_row = 0.214 ns
    f2a_r8 = eval_floor_curve(
        c_run_scan=p10("pass1_thin_run"),
        c_strip_elim=15.0,
        c_hop_fn=lambda mv: p10("rand_hop_mlp_open_l1"),
        c_emit_word=p10("word_copy_le16"),
        c_emit_byte=p10("word_copy_chunk32_byte"),
        c_wire_row=p10("wire_row"),
    )

    # F2b: Plausible Co-Designed Floor WITHOUT Free R8 (realistic BWT-order cache curve, realistic V6+BM8 strip engine = 32 ns/strip)
    f2b_real = eval_floor_curve(
        c_run_scan=p10("pass1_thin_run"),
        c_strip_elim=32.0,
        c_hop_fn=lambda mv: hop_ns_bwt_order(mv, 1.0),
        c_emit_word=p10("word_copy_le16"),
        c_emit_byte=p10("word_copy_chunk32_byte"),
        c_wire_row=p10("wire_row"),
    )

    # F3: Fixed-Algorithm Open Microarch Floor (directly from i9-floors.json: pass1+ind+wire+chase+spell excl settle)
    f3_open_microarch_x4 = 69.58 + (23.51 + 56.87 + 19.61) + 22.86 + 99.10 + (125.84 - 37.55)  # note: settle floor = 37.55 ms (14 cyc/64B)

    print("\n" + "=" * 88)
    print("PART 2: WHOLE-SPAN PRIMITIVE FLOORS & GAP vs TODAY'S 10t_par_fused (694.65 ms span)")
    print("=" * 88)
    for name, fdict in [
        ("F0  Silicon I/O only (0 compute)", {"span_x4_ms": f0_x4, "w_cut": 0, "m_opt": 0, "k_strips": 0}),
        ("F1  Hard primitive floor (free R8, 13cyc/strip)", f1_hard),
        ("F2a Co-designed floor (free R8, 15ns/strip)", f2a_r8),
        ("F2b Co-designed floor (BWT cache, 32ns/strip)", f2b_real),
        ("F3  Open fixed-algo microarch floor (#3759)", {"span_x4_ms": f3_open_microarch_x4, "w_cut": 16, "m_opt": m, "k_strips": strips}),
    ]:
        sp = fdict["span_x4_ms"]
        gap_ms = meas_span_x4 - sp
        ratio = meas_span_x4 / sp
        whole_wall = (surround_x4 + sp) * pf["kappa"]
        gb_s = (OUT_BYTES_X4 / 1e9) / (whole_wall / 1e3)
        print(
            f"  {name:48s}: span={sp:6.1f} ms | gap={gap_ms:+6.1f} ms ({ratio:4.2f}x) | "
            f"opt w_cut={fdict['w_cut']:2d}, m={fdict['m_opt']/1e6:5.2f}M | whole={whole_wall:5.1f} ms ({gb_s:5.2f} GB/s)"
        )
        if "scan_x4" in fdict:
            print(
                f"      breakdown (x4 ms): scan={fdict['scan_x4']:.1f} + elim={fdict['elim_x4']:.1f} "
                f"+ wire={fdict['wire_x4']:.1f} + hop={fdict['hop_x4']:.1f} + emit={fdict['emit_x4']:.1f}"
            )

    # =========================================================================
    # PART 3: ENUMERATE & PRICE CO-DESIGNED FAMILIES WHOLE ON ALL 233 BLOCKS
    # =========================================================================
    # Anchor all candidates to measured 10t_par_fused (109.08 ms wall, 694.65 ms span,
    # 386.62 ms fixed surround, kappa = 0.100882, 10-core saturation scale s10c = 1.0474).
    # For any candidate that also reduces mtf_rle2 (Family 1 fused MTF producers), we show
    # BOTH `span_x4_ms` (pass1..spelling) AND `mtf_delta_x4_ms` so whole-decode wall is exact!

    candidates: list[dict[str, Any]] = []

    def add_cand(
        family: str,
        name: str,
        m_hops: float,
        c_in_x4: float,
        c_elim_x4: float,
        c_hop_x4: float,
        c_emit_x4: float,
        mtf_delta_x4: float = 0.0,
        notes: str = "",
        is_oracle: bool = False,
    ) -> None:
        span_x4 = c_in_x4 + c_elim_x4 + c_hop_x4 + c_emit_x4
        eff_total_cpu_x4 = surround_x4 + mtf_delta_x4 + span_x4
        wall_ms = eff_total_cpu_x4 * pf["kappa"]
        gb_s = (OUT_BYTES_X4 / 1e9) / (wall_ms / 1e3)
        delta_span_x4 = (span_x4 + mtf_delta_x4) - meas_span_x4
        c_rem = (c_in_x4 + c_elim_x4) * 1e6 / (4.0 * max(1.0, n - m_hops)) if m_hops < n else float("inf")
        candidates.append({
            "family": family,
            "name": name,
            "m_x1": m_hops,
            "rem_x1": n - m_hops,
            "c_in_x4": c_in_x4,
            "c_elim_x4": c_elim_x4,
            "c_hop_x4": c_hop_x4,
            "c_emit_x4": c_emit_x4,
            "mtf_delta_x4": mtf_delta_x4,
            "span_x4": span_x4,
            "span_plus_mtf_delta_x4": span_x4 + mtf_delta_x4,
            "delta_vs_base_cpu_x4": delta_span_x4,
            "wall_ms": wall_ms,
            "delta_wall_ms": wall_ms - pf["wall_ms"],
            "gb_s": gb_s,
            "ctor_ns_per_rem": c_rem,
            "is_oracle": is_oracle,
            "notes": notes,
        })

    # Helper for measured-anchored baseline stages
    b_p1 = meas_span_stages_x4["pass1"]
    b_ind = meas_span_stages_x4["induction"]
    b_wire = meas_span_stages_x4["wiring"]
    b_chase = meas_span_stages_x4["chase_or_walk"]
    b_spell = meas_span_stages_x4["spelling"]

    # --- Family 0: Baseline & Fixed-Representation Microarch Reference ---
    add_cand("F0-Base", "Open-Shipped (LIMIT=16, 10t_par_fused meas)", m, b_p1 + b_wire, b_ind, b_chase, b_spell, 0.0, "PR #3762 measured 109.08 ms")
    # Note: POOLED_FROM=64 KiB already preserves out.len() in 10t_par_fused (#3678 row 181), so out.resize zero-fill is ALREADY ~0 ms on 10t_par_fused!
    # V6b (-16.7 ms) + BM8 (-15.0 ms on V6 elim) + P6 (-25.3 ms) + PB6 (-9.0 ms on P6 spell)
    add_cand("F0-Ref", "Open-Microarch (V6b+BM8+P6+PB6, fixed repr)", m, b_p1 + b_wire, b_ind - 31.7, b_chase, b_spell - 34.3, 0.0, "Same repr, microarch only (no double-counted zero-fill)")

    # --- Family 1: Fused Producers Built Directly From MTF/Run Stream ---
    # F1a: FusedMtfOutQ (mtf-fold: eliminates 32.6 MB records write/read, keeps OutQ16 chunking)
    # Measured in 2026-11-27 mtf-fold-batch-measure: A5+A6a saves ~-13%..25% on pre-Slot8 MTF+Pass1 (~-30 ms x4 against Slot8)
    add_cand("F1-Fused", "F1a: FusedMtfOutQ (mtf-fold, keeps OutQ16)", m, (b_p1 - 40.0) + b_wire, b_ind, b_chase, b_spell, +10.0, "Fuses MTF->OutQ16+Strips; keeps 346 KiB L3-spilling OutQ16")

    # F1b: SplitMtf + BranchlessFlatQ-u16 + AVX2 FlatWire (EXACT 233/233 KERNEL MEASURED, JCC-32B vs CHUNK=1008!)
    # Measured VM (JCC-32B, 2 MiB L2): MTF 54.69->62.69 (1.1463x, +18.88 ms x4),
    # Pass1 49.31->22.64 (0.4591x, -72.28 ms x4), Wire 22.48->19.64 (0.8737x, -6.99 ms x4).
    # Net conservative VM-scaled (BEFORE i9 256 KiB L2 residency bonus: OutQ 1/233 -> FlatQ 185/233 fit L2!): -60.39 ms x4!
    mtf_x4_base = st_pf["mtf_rle2"]
    f1b_mtf_delta = mtf_x4_base * (62.69 / 54.69 - 1.0)
    f1b_p1 = b_p1 * (22.64 / 49.31)
    f1b_wire = b_wire * (19.64 / 22.48)
    add_cand("F1-Fused", "F1b: SplitMtf + BranchlessFlatQ-u16 (kernel meas)", m, f1b_p1 + f1b_wire, b_ind, b_chase, b_spell, f1b_mtf_delta, "233/233 exact kernel (-17.0% prod JCC32B, 185/233 fit i9 L2 vs 1/233 OutQ)")

    # F1b-u32: SplitMtf + BranchlessFlatQ-u32 (kernel measured JCC-32B: MTF 63.94, Pass1 28.57, Wire 18.21)
    f1b32_mtf_delta = mtf_x4_base * (63.94 / 54.69 - 1.0)
    f1b32_p1 = b_p1 * (28.57 / 49.31)
    f1b32_wire = b_wire * (18.21 / 22.48)
    add_cand("F1-Fused", "F1c: SplitMtf + BranchlessFlatQ-u32 (kernel meas)", m, f1b32_p1 + f1b32_wire, b_ind, b_chase, b_spell, f1b32_mtf_delta, "233/233 exact kernel (-11.8% prod JCC32B, 461 KiB spills i9 L2)")

    # F1d: ThinCntMtf + FlatQ-u16 (partial/add-on ablation, kernel measured JCC-32B: MTF 65.50, Pass1 44.12, Wire 19.66 -> LOSES!)
    f1d_mtf_delta = mtf_x4_base * (65.50 / 54.69 - 1.0)
    f1d_p1 = b_p1 * (44.12 / 49.31)
    f1d_wire = b_wire * (19.66 / 22.48)
    add_cand("F1-Fused", "F1d: ThinCntMtf + FlatQ-u16 (partial ablation)", m, f1d_p1 + f1d_wire, b_ind, b_chase, b_spell, f1d_mtf_delta, "233/233 exact kernel (+2.9% LOSER: 2-array MTF + branchy Pass1)")

    # F1e: Co-Designed Full Stack (SplitMtf+FlatQ-u16 + V6b/BM8 + P6/PB6)
    add_cand("F1-Fused", "F1e: SplitMtf+FlatQ-u16 + V6b/BM8 + P6/PB6", m, f1b_p1 + f1b_wire, b_ind - 31.7, b_chase, b_spell - 34.3, f1b_mtf_delta, "Co-designed producer + microarch consumer/induction stack")

    # --- Family 2: Run-Granular Representations (Blog 2026-11-08 & Run Network) ---
    # Move structures (c = 2, 4, 8):
    p_l1, p_l2, p_l3 = p10("rand_hop_mlp_open_l1"), p10("rand_hop_mlp_open_l2"), p10("rand_hop_mlp_open_l3")
    raw_r0 = (1 - 0.8705) * p_l1 + (0.8705 - 0.3204) * p_l2 + 0.3204 * p_l3
    for c_val in (2, 4, 8):
        rp = sum(r[f"c{c_val}_iv"] for r in mv_rows)
        ff = sum(r[f"c{c_val}_ff"] for r in mv_rows)
        l1m = sum(r[f"c{c_val}_l1_16l"] * r["n"] for r in mv_rows) / n
        l2m = sum(r[f"c{c_val}_l2_16l"] * r["n"] for r in mv_rows) / n
        c_mv_ctor_x4 = 4.0 * s10c * (r_max * p10("radix_pass_8b") + rp * 6.0) / 1e6
        raw_mv = max(0.0, 1.0 - l1m) * p_l1 + max(0.0, l1m - l2m) * p_l2 + l2m * p_l3
        hop_ns = 1.390 * (raw_mv / raw_r0) + 1.25 + (ff / n) * 0.80
        c_mv_hop_x4 = 4.0 * s10c * (n * hop_ns) / 1e6
        c_mv_emit_x4 = 4.0 * s10c * (n * 0.15) / 1e6
        add_cand("F2-RunGran", f"F2a: MoveStruct (c={c_val}, r'={rp/1e6:.1f}M, H=n)", n, c_mv_ctor_x4, 0.0, c_mv_hop_x4, c_mv_emit_x4, 0.0, f"W={rp*8/233/1024:.0f}KiB, ff={ff/n:.2f}/step, L2={l2m:.1%}")

    # Multi-step Psi^k move structures (k = 2, 4, 8):
    for k_step, iv_cnt, rec_bytes in [
        (2, sum(r["psi2_iv"] for r in psi_rows), 10),
        (4, sum(r["psi4_iv"] for r in psi_rows), 12),
        (8, 29_634_974.0, 16),
    ]:
        h_steps = n / k_step
        w_kib = (iv_cnt * rec_bytes / 233.0) / 1024.0
        c_k_ctor_x4 = 4.0 * s10c * (r_max * p10("radix_pass_8b") + (k_step - 1) * iv_cnt * 12.0 + iv_cnt * 6.0) / 1e6
        t_l2 = min(0.95, max(0.15, 0.14 + 0.1804 * math.log(max(w_kib, 256.0) / 256.0) / math.log(445.0 / 256.0)))
        t_l1 = min(0.98, 0.80 + 0.0705 * math.log(max(w_kib, 256.0) / 256.0) / math.log(445.0 / 256.0))
        raw_k = (1 - t_l1) * p_l1 + (t_l1 - t_l2) * p_l2 + t_l2 * p_l3
        hop_ns = 1.390 * (raw_k / raw_r0) + 1.40
        c_k_hop_x4 = 4.0 * s10c * (h_steps * hop_ns) / 1e6
        c_k_emit_x4 = 4.0 * s10c * (h_steps * 0.35 + n * p10("word_copy_chunk32_byte")) / 1e6
        add_cand("F2-RunGran", f"F2b: MultiStep Move Psi^{k_step} (iv={iv_cnt/1e6:.1f}M, H=n/{k_step})", h_steps, c_k_ctor_x4, 0.0, c_k_hop_x4, c_k_emit_x4, 0.0, f"W={w_kib:.0f}KiB ({rec_bytes}B/iv), {k_step}B/hop")

    # Hybrid Psi_m Move Structure
    psi_m_iv = sum(r["psi_m_iv"] for r in psi_rows)
    w_psim_kib = (psi_m_iv * 8.0 / 233.0) / 1024.0
    c_psim_wire_x4 = 4.0 * s10c * (psi_m_iv * 8.0 + bands * p10("wire_band")) / 1e6
    c_psim_hop_x4 = b_chase * (481.0 / 445.0) ** 0.3 + 4.0 * s10c * (m * 1.40) / 1e6
    add_cand("F2-RunGran", "F2c: Hybrid Thick-WordIET + Psi_m MoveStruct", m, b_p1 + c_psim_wire_x4, b_ind, c_psim_hop_x4, b_spell, 0.0, f"iv={psi_m_iv/1e6:.2f}M (W={w_psim_kib:.0f}KiB > 445KiB links!)")

    # Run-Network Series-Reduced Core
    core_rows = sum(r["core_rows"] for r in rn_rows)
    core_arcs = sum(r["core_arcs"] for r in rn_rows)
    rn_arcs = sum(r["arcs"] for r in rn_rows)
    c_rn_in_x4 = 4.0 * s10c * (r_max * p10("radix_pass_8b") + rn_arcs * p10("interval_isect") + core_rows * p10("wire_row")) / 1e6
    c_rn_hop_x4 = 4.0 * s10c * (core_rows * hop_ns_bwt_order(core_rows)) / 1e6
    c_rn_emit_x4 = 4.0 * s10c * (core_rows * p10("word_copy_le16") + n * p10("word_copy_chunk32_byte")) / 1e6
    add_cand("F2-RunGran", "F2d: RunNetwork Series-Reduced Core (m=107.5M)", core_rows, c_rn_in_x4, 0.0, c_rn_hop_x4, c_rn_emit_x4, 0.0, f"core_rows={core_rows/n:.1%}n, arcs={core_arcs/1e6:.2f}M")

    # Full Run-Granular WordIET (LIMIT = 0 / Cells DAG)
    lim0_steps = sum(r["lim0_steps"] for r in el_rows)
    lim0_puts = sum(r["lim0_puts"] for r in el_rows)
    c_l0_in_x4 = 4.0 * s10c * (r_max * p10("elim_construct_strip") * 0.5) / 1e6
    c_l0_elim_x4 = 4.0 * s10c * (lim0_steps * 12.0 + lim0_puts * p10("put_inline_le16")) / 1e6
    c_l0_emit_x4 = 4.0 * s10c * (n * 0.45) / 1e6
    add_cand("F2-RunGran", "F2e: FullRun WordIET (LIMIT=0 / Cells DAG)", 233.0, c_l0_in_x4, c_l0_elim_x4, 0.0, c_l0_emit_x4, 0.0, f"{lim0_steps/1e6:.1f}M steps, 1.0MiB L3 arena")

    # --- Family 3: Consumer-Shaped Layouts Emitted by Construction ---
    lo_l1 = sum(r["lord_l1"] * r["m"] for r in ly_rows) / m
    lo_l2 = sum(r["lord_l2"] * r["m"] for r in ly_rows) / m
    raw_lo = (1 - lo_l1) * p_l1 + (lo_l1 - lo_l2) * p_l2 + lo_l2 * p_l3
    add_cand("F3-Layout", "F3a: L-Order Links (zero-cost structural)", m, b_p1 + b_wire, b_ind, b_chase * (raw_lo / raw_r0), b_spell, 0.0, f"L1={lo_l1:.3f}, L2={lo_l2:.3f} (0 gain)")

    hc_l1 = sum(r["hotcold_l1"] * r["m"] for r in ly_rows) / m
    hc_l2 = sum(r["hotcold_l2"] * r["m"] for r in ly_rows) / m
    raw_hc = (1 - hc_l1) * p_l1 + (hc_l1 - hc_l2) * p_l2 + hc_l2 * p_l3
    add_cand("F3-Layout", "F3b: Hot/Cold Split Links (non-lit first)", m, b_p1 + b_wire, b_ind, b_chase * (raw_hc / raw_r0), b_spell, 0.0, f"L1={hc_l1:.3f}, L2={hc_l2:.3f} (0 gain)")

    p3_l1 = sum(r["pack3b_l1"] * r["m"] for r in ly_rows) / m
    p3_l2 = sum(r["pack3b_l2"] * r["m"] for r in ly_rows) / m
    raw_p3 = (1 - p3_l1) * p_l1 + (p3_l1 - p3_l2) * p_l2 + p3_l2 * p_l3
    esc_rows = m * 0.1395
    c_p3_wire_add = 4.0 * s10c * (m * 1.2 + esc_rows * 4.0) / 1e6
    c_p3_chase = b_chase * (raw_p3 / raw_r0) + 4.0 * s10c * (m * 0.25 + esc_rows * 3.65) / 1e6
    c_p3_spell = b_spell + 4.0 * s10c * (esc_rows * 3.0) / 1e6
    add_cand("F3-Layout", "F3c: Pack3B-Top63 Links (18b+6b, 13.95% esc)", m, b_p1 + b_wire + c_p3_wire_add, b_ind, c_p3_chase, c_p3_spell, 0.0, f"L2={p3_l2:.1%} (-30ms chase), crushed by +136ms escapes")

    t2_cross = sum(r["tile2_cross"] * r["m"] for r in ly_rows) / m
    raw_l2only = (1 - 0.80) * p_l1 + (0.80 - 0.0625) * p_l2 + 0.0625 * p_l3
    c_t2_chase = b_chase * (raw_l2only / raw_r0) + 4.0 * s10c * (m * t2_cross * 3.5) / 1e6
    add_cand("F3-Layout", "F3d: Software Cache-Tiled Chase (P=2 L2 tiles)", m, b_p1 + b_wire, b_ind, c_t2_chase, b_spell, 0.0, f"{t2_cross:.1%} cross-tile queue (+166ms > -57ms L3)")

    # F3e: ZeroEvac measured directly in flatq_kernel.rs: 0.60 ms VM 1x (~1.0 ms x4 i9 = 0.10 ms wall, negligible!)
    add_cand("F3-Layout", "F3e: ZeroEvac Tour Scratch (kernel meas)", m, b_p1 + b_wire, b_ind, b_chase, b_spell - 1.0, 0.0, "Measured 0.60 ms VM 1x (~1.0 ms x4 i9; negligible)")

    raw_r8 = (1 - 0.0626) * p_l1 + 0.0626 * p_l3
    add_cand("F3-Layout", "F3f: R8 Oracle Tour Order (0-cost ceiling)", m, b_p1 + b_wire, b_ind, b_chase * (raw_r8 / raw_r0), b_spell, 0.0, "ORACLE: impossible without chasing cycle first", is_oracle=True)

    # --- Family 4: Alternative Elimination Forms & Compression Regimes ---
    r_steps_c = sum(r["r_steps"] for r in el_rows)
    l_steps_c = sum(r["l_steps"] for r in el_rows)
    r_puts_c = sum(r["r_puts"] for r in el_rows)
    l_puts_c = sum(r["l_puts"] for r in el_rows)
    l_ind_x4 = b_ind * (0.184 + 0.203 + 0.613 * (0.593 * (l_steps_c / r_steps_c) + 0.407 * (l_puts_c / r_puts_c)))
    add_cand("F4-AltElim", "F4a: LeftEnd WordIET (mirrored elimination)", m, b_p1 + b_wire, l_ind_x4, b_chase, b_spell, 0.0, f"+{(l_steps_c/r_steps_c-1)*100:.1f}% steps, +{(l_puts_c/r_puts_c-1)*100:.1f}% puts vs RightEnd")

    # F4b: Co-Designed SplitMtf+FlatQ+V6BM8+P6PB6 re-thresholded at LIMIT=12 and LIMIT=8
    lim_by_l = {int(r["limit"]): r for r in lim_rows}
    base_l16 = lim_by_l[16]
    for lim_v in (12, 8):
        lr = lim_by_l[lim_v]
        m_v = lr["m"]
        strip_r = lr["strips"] / base_l16["strips"]
        step_r = lr["steps"] / base_l16["steps"]
        put_r = lr["puts"] / base_l16["puts"]
        band_r = lr["bands"] / base_l16["bands"]
        ls_r = lr["long_spells"] / base_l16["long_spells"]
        m_r = m_v / base_l16["m"]
        p1_v = f1b_p1 * (1.0 - (lr["strips"] - base_l16["strips"]) / thin_runs)
        wire_v = f1b_wire * (0.36 * m_r + 0.64 * band_r)
        ind_v = (b_ind - 31.7) * (0.184 * strip_r + 0.613 * (0.593 * step_r + 0.407 * put_r) + 0.203 * band_r)
        raw_v = (1 - lr["l1_miss_8l"]) * p_l1 + (lr["l1_miss_8l"] - lr["l2_miss_8l"]) * p_l2 + lr["l2_miss_8l"] * p_l3
        chase_v = b_chase * m_r * (raw_v / raw_r0)
        spell_v = (b_spell - 34.3) * (0.45 * m_r + 0.55 * ls_r)
        add_cand("F4-AltElim", f"F4b: CoDesigned SplitFlatQ+V6BM8+P6 at LIMIT={lim_v}", m_v, p1_v + wire_v, ind_v, chase_v, spell_v, f1b_mtf_delta * strip_r ** 0.3, f"m={(m_r-1)*100:+.1f}%, L2={lr['l2_miss_8l']:.1%}")

    # F4d: FM-Index Wavelet-Tree Backward LF (H = n, rank_wavefront_op = 5.20 ns 10T)
    c_fm_ctor_x4 = 4.0 * s10c * (n * 0.60) / 1e6  # wavelet-tree construction over L
    c_fm_hop_x4 = 4.0 * s10c * (n * p10("rank_wavefront_op")) / 1e6
    c_fm_emit_x4 = 4.0 * s10c * (n * 0.15) / 1e6
    add_cand("F4-AltElim", "F4c: FM-Index Wavelet-Tree Backward LF (H=n)", n, c_fm_ctor_x4, 0.0, c_fm_hop_x4, c_fm_emit_x4, 0.0, "5.20 ns/rank x 209.7M = 4,570 ms")

    # F4e: Historical Sparse-Anchor (top-3gram v5e online best, scaled from #3763)
    # #3763: m = -78.6% (5.68M), E_1t = 12.1 ms on 116b (~24.2 ms 1x), C_1t = 162 ms on 116b (~324 ms 1x -> ~1,460 ms x4 10T)
    add_cand("F4-AltElim", "F4d: SparseAnchor top-3gram v5e (online #3763)", m * 0.214, 140.0, 1320.0, 48.0, 68.0, 0.0, "-78.6% m consumer, 1,460 ms constructor")

    # F4f: BandBipartite v9 (online #3763)
    add_cand("F4-AltElim", "F4e: BandBipartite v9 nat (online #3763)", m * 0.335, 180.0, 760.0, 72.0, 82.0, 0.0, "-66.5% m consumer, 940 ms constructor")

    # F4g: 2-Step Literal Oracle & W3-bounded (#3768)
    # Oracle: -38.1% m (16.45M), S_m = 129.4 ms saved on x4
    add_cand("F4-AltElim", "F4f: 2-Step Literal Oracle (0-cost, #3768)", m * 0.619, b_p1 + b_wire - 24.0, b_ind, b_chase - 72.0, b_spell - 37.0, 0.0, "ORACLE: -38.1% m at 0 cost", is_oracle=True)
    add_cand("F4-AltElim", "F4g: 2-Step Literal + W3 Scatter Floor (#3768)", m * 0.619, b_p1 + b_wire - 24.0 + 125.0, b_ind, b_chase - 72.0, b_spell - 37.0, 0.0, "Irreducible W3 scatter (+125 ms x4) kills even 0ns oracle")

    candidates.sort(key=lambda x: x["wall_ms"])

    print("\n" + "=" * 112)
    print("PART 3: WHOLE-SPAN PRICING OF ALL CO-DESIGNED FAMILIES ON 233 OPEN BLOCKS (Wikidata x4, 10t_par_fused)")
    print("=" * 112)
    print(f"{'Candidate':48s} | {'m (M)':>6s} | {'Ctor x4':>8s} | {'Cons x4':>8s} | {'Span+ΔMTF':>9s} | {'Wall ms':>7s} | {'GB/s':>5s}")
    print("-" * 112)
    for c in candidates:
        ctor = c["c_in_x4"] + c["c_elim_x4"]
        cons = c["c_hop_x4"] + c["c_emit_x4"]
        tag = "*" if c["is_oracle"] else " "
        print(
            f"{tag}{c['name']:47s} | {c['m_x1']/1e6:6.2f} | {ctor:8.1f} | {cons:8.1f} | "
            f"{c['span_plus_mtf_delta_x4']:9.1f} | {c['wall_ms']:7.2f} | {c['gb_s']:5.2f}"
        )

    # Save structured JSON summary for journal & reproducibility
    out = {
        "part1_measured_10t_par_fused": pf,
        "part1_span_reproduction": {
            "measured_span_x4_ms": meas_span_x4,
            "surround_x4_ms": surround_x4,
            "settle_l1_x4_ms": settle_l1_x4_ms,
            "paper_span_10t_stream_x4_ms": paper_span_x4,
            "saturation_scale_10c": s10c,
            "memory_passes_1x_mb": mem_passes_mb,
            "total_memory_traffic_1x_mb": tot_mem_mb,
            "ctor_ns_per_removed_row_10t_pf": (b_p1 + b_ind + b_wire) * 1e6 / (4.0 * rem),
            "elim_ns_per_removed_row_10t_pf": b_ind * 1e6 / (4.0 * rem),
        },
        "part2_floors": {
            "F0_silicon_io_only": {"span_x4_ms": f0_x4},
            "F1_hard_primitive": f1_hard,
            "F2a_codesigned_free_r8": f2a_r8,
            "F2b_codesigned_bwt_cache": f2b_real,
            "F3_open_microarch": {"span_x4_ms": f3_open_microarch_x4},
        },
        "part3_candidates": candidates,
    }
    (RES / "whole-span-model.json").write_text(json.dumps(out, indent=2) + "\n")
    print(f"\nWrote {RES / 'whole-span-model.json'}")


if __name__ == "__main__":
    main()
