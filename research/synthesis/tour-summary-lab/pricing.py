"""Constructor, storage, composition, and application pricing model anchored to mibz2 i9 data.

Reads exact counts from:
  - research/cost-map/results/block-costs.tsv (all 233 Open Wikidata blocks)
  - research/cost-map/results/i9-prices.json (calibrated i9-10900K atlas_primitives & counts_x1)

Strictly enforces `docs/journal/2026-12-29-performance-interfaces/README.md` §4:
  - Separately reports summary bytes, retained backing storage (never hiding decoded transcripts!),
    construction cost, composition cost, and consumption/application cost.
  - Explicitly labels measured i9 anchors vs analytical estimates (no fabricated hardware timings).
  - Evaluates break-even granularity across per-edge (m), per-band (puts/bands), and per-lane (16/blk).
"""

from __future__ import annotations

import csv
import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Dict, List


REPO_ROOT = Path(__file__).resolve().parents[3]
BLOCK_COSTS_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "block-costs.tsv"
I9_PRICES_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "i9-prices.json"


def load_wikidata_open_stats() -> Dict[str, Any]:
    with BLOCK_COSTS_PATH.open() as f:
        rows = [r for r in csv.DictReader(f, delimiter="\t") if r["is_open"] == "1"]
    assert len(rows) == 233, f"Expected 233 Open blocks, got {len(rows)}"

    def col_sum(c: str) -> int:
        return sum(int(r[c]) for r in rows)

    def col_max(c: str) -> int:
        return max(int(r[c]) for r in rows)

    n_blocks = len(rows)
    n_bytes = col_sum("n")
    m_rows = col_sum("m")
    bands = col_sum("bands")
    puts = col_sum("puts")
    put_bytes = col_sum("put_bytes")
    long_spells = col_sum("long_spells")
    rle1_runs = col_sum("rle1_runs")

    # Upper bound on fraction of segments containing an RLE1 quartet at each granularity:
    # Even if every RLE1 run hits a distinct segment (worst-case zero clustering):
    qf_edge_frac_lb = 1.0 - min(1.0, rle1_runs / m_rows)
    qf_band_frac_lb = 1.0 - min(1.0, rle1_runs / bands)
    # At 16 lanes per block (3,728 lanes total), mean runs/lane = 12,026 / 3,728 = 3.23 -> most lanes have >=1 run!
    # Check exact block-level distribution: how many blocks have rle1_runs == 0 vs > 0?
    zero_rle_blocks = sum(1 for r in rows if int(r["rle1_runs"]) == 0)
    # Poisson estimate of quartet-free fraction at chunk size S bytes (lambda = rle1_runs * S / n_bytes):
    import math
    rate_per_byte = rle1_runs / n_bytes
    qf_at_stride = {
        str(stride): math.exp(-rate_per_byte * stride)
        for stride in (8, 64, 256, 1024, 4096, 16384, 56250)
    }

    return {
        "blocks_open": n_blocks,
        "n_bytes": n_bytes,
        "m_rows": m_rows,
        "bands": bands,
        "puts": puts,
        "put_bytes": put_bytes,
        "long_spells": long_spells,
        "rle1_runs": rle1_runs,
        "mean_bytes_per_row": n_bytes / m_rows,
        "mean_bytes_per_band": n_bytes / bands,
        "mean_rle1_runs_per_block": rle1_runs / n_blocks,
        "zero_rle_blocks": zero_rle_blocks,
        "qf_edge_frac_lower_bound": qf_edge_frac_lb,
        "qf_band_frac_lower_bound": qf_band_frac_lb,
        "qf_poisson_by_stride_bytes": qf_at_stride,
        "max_m_block": col_max("m"),
        "max_bands_block": col_max("bands"),
        "max_rle1_runs_block": col_max("rle1_runs"),
    }


def load_i9_anchors() -> Dict[str, Any]:
    d = json.loads(I9_PRICES_PATH.read_text())
    ap = d["atlas_primitives"]
    return {
        "seq_read_l1l2_ns_10t": ap["seq_read_l1l2_byte"]["ns_10t"],          # 0.006 ns/B
        "word_copy_le16_ns_10t": ap["word_copy_le16"]["ns_10t"],              # 0.52 ns/visit
        "word_copy_long_ns_10t": ap["word_copy_long_exit"]["ns_10t"],         # 14.11 ns/visit
        "word_copy_chunk32_ns_10t": ap["word_copy_chunk32_byte"]["ns_10t"],   # 0.017 ns/B
        "rand_hop_mlp_open_l2_ns_10t": ap["rand_hop_mlp_open_l2"]["ns_10t"],  # 1.33 ns/hop
        "rand_hop_mlp_open_l3_ns_10t": ap["rand_hop_mlp_open_l3"]["ns_10t"],  # 4.45 ns/hop
        "put_inline_le16_ns_10t": ap["put_inline_le16"]["ns_10t"],            # 5.55 ns/put
        "put_cold_gt16_ns_10t": ap["put_cold_gt16"]["ns_10t"],                # 13.8 ns/put
        "put_byte_ns_10t": ap["put_byte"]["ns_10t"],                          # 0.095 ns/B
        "settle_l1_byte_ns_10t": ap["settle_l1_byte"]["ns_10t"],              # 0.095 ns/B (fused RLE1+CRC)
        "rle1_unfused_byte_ns_10t": ap["rle1_unfused_byte"]["ns_10t"],        # 0.25 ns/B
        "crc_unfused_byte_ns_10t": ap["crc_unfused_byte"]["ns_10t"],          # 0.0608 ns/B
        # Measured RLE1-only share inside 10t_direct (docs/journal/2026-12-21-representation-programme.md §Budget):
        # 14.523 active CPU ms x4 = 3.631 active CPU ms x1 (~1.45 ms wall at 10T x4)
        "rle1_stage_core_ms_x1_measured": 14.523 / 4.0,
        "rle1_stage_core_ms_x4_measured": 14.523,
        "crc_stage_core_ms_x4_measured": 50.640,
        # Analytical CPU estimates (explicitly flagged as paper estimates, NOT i9 measurements!):
        # At 4.881 GHz (10T all-core turbo from i9-prices.json): 1 cycle = 0.205 ns.
        "est_cycle_ns_10t": 1.0 / 4.881,
        "est_qf3_combine_ns": 1.5,        # ~7 cycles branchless/cmov arithmetic
        "est_qf4_combine_ns": 2.0,        # ~10 cycles (no seam quartet; >99.9% fast path)
        "est_twotrack_combine_ns": 6.0,   # ~30 cycles (2 evals + 2 adds + mod5/branch)
        "est_fivecase_combine_ns": 15.0,  # ~73 cycles (10 lookups + 5 adds)
        "est_dag_join_ns": 3.5,           # ~17 cycles (16B node store + byte_len add)
        "est_rle1_fsm_byte_ns": 0.45,     # ~2.2 cycles/B scalar RLE1 scan per track
    }


def price_all_candidates() -> Dict[str, Any]:
    stats = load_wikidata_open_stats()
    anc = load_i9_anchors()

    n = stats["n_bytes"]
    m = stats["m_rows"]
    bands = stats["bands"]
    puts = stats["puts"]
    put_bytes = stats["put_bytes"]
    rle1_runs = stats["rle1_runs"]
    n_blks = stats["blocks_open"]
    rle1_budget_x1_ms = anc["rle1_stage_core_ms_x1_measured"]  # 3.631 ms active core-ms x1

    # Helper to compute active core-ms (x1 = 233 Open blocks) from ns
    def ns_to_ms(total_ns: float) -> float:
        return round(total_ns / 1e6, 3)

    # Baseline Open backing table per block: 4m edges + put_bytes word tape
    open_backing_bytes_total = 4 * m + put_bytes
    open_backing_kib_per_blk = round(open_backing_bytes_total / n_blks / 1024.0, 1)

    candidates: List[Dict[str, Any]] = []

    # -----------------------------------------------------------------------
    # 1. C1_TourSpell recipe variants (pricing backing storage honestly!)
    # -----------------------------------------------------------------------
    # Baseline chase + spell (x1 233 Open blocks, 10T active core-ms):
    # Mix of L2/L3 hops: use calibrated 2.11 ns/m from distillate_m3_i9 + long_spells*14.11 ns
    baseline_chase_spell_ms_x1 = ns_to_ms(m * 2.11 + stats["long_spells"] * anc["word_copy_long_ns_10t"])

    candidates.append({
        "id": "C1_RowSpan_Lazy",
        "consumer": "C1_TourSpell",
        "origin": "Synthesized C1 survivor (lazy row-span recipe)",
        "summary_bytes_per_seg": 24,
        "backing_storage_kib_per_blk": open_backing_kib_per_blk,
        "backing_note": "Full (psi[0..m], words) backing table charged (4m + put_bytes)",
        "granularity": "per-lane (16/blk = 3,728 segs)",
        "build_core_ms_x1": 0.01,  # O(1) over existing wired graph
        "compose_core_ms_x1": ns_to_ms(3728 * 1.5),
        "apply_core_ms_x1": baseline_chase_spell_ms_x1,
        "verdict": "NO_CHASE_REDUCTION (defers all m dependent hops to application)",
    })

    candidates.append({
        "id": "C1_TokenSeq_TourTape",
        "consumer": "C1_TourSpell",
        "origin": "Shipped Chase->Spelling TourTape (ChaseSpelling.lean B6)",
        "summary_bytes_per_seg": 20,
        "backing_storage_kib_per_blk": round((2 * m + put_bytes) / n_blks / 1024.0, 1),
        "backing_note": "2 B/step TourTape + word dictionary charged",
        "granularity": "full tour (m=26.6M tokens)",
        "build_core_ms_x1": ns_to_ms(m * 2.11),  # Chase pays m dependent hops to produce tape
        "compose_core_ms_x1": ns_to_ms(m * 0.25),
        "apply_core_ms_x1": ns_to_ms((m - stats["long_spells"]) * anc["word_copy_le16_ns_10t"] + stats["long_spells"] * anc["word_copy_long_ns_10t"]),
        "verdict": "BASELINE_DECOUPLED_TAPE (already mapped in B6; 2B/code literal overhead)",
    })

    candidates.append({
        "id": "C1_ConcatDAG_NestedRef",
        "consumer": "C1_TourSpell",
        "origin": "Synthesized C1 survivor (SLP / NestedRef.lean)",
        "summary_bytes_per_seg": 20,
        "backing_storage_kib_per_blk": round((16 * puts + put_bytes) / n_blks / 1024.0, 1),
        "backing_note": "16 B/DAG node (puts=1.65M) + base word dictionary charged",
        "granularity": "elimination puts (1.65M nodes)",
        "build_core_ms_x1": ns_to_ms(puts * anc["est_dag_join_ns"]),
        "compose_core_ms_x1": ns_to_ms(puts * anc["est_dag_join_ns"]),
        "apply_core_ms_x1": ns_to_ms(m * 2.11 + n * anc["word_copy_chunk32_ns_10t"]),
        "verdict": "CONSERVED_LEAVES (NestedRef.lean: m leaf derefs on non-periodic; O(log q) win ONLY on periodic wraparound)",
    })

    candidates.append({
        "id": "C1_FlatBytes_TranscriptTrap",
        "consumer": "C1_TourSpell",
        "origin": "Naive flattened-bytes summary (README §4 anti-pattern)",
        "summary_bytes_per_seg": 24,
        "backing_storage_kib_per_blk": round(n / n_blks / 1024.0, 1),
        "backing_note": "FULL 879 KiB/blk decoded transcript charged (NOT hidden behind a pointer!)",
        "granularity": "full tour (209.7 MB materialized)",
        "build_core_ms_x1": round(baseline_chase_spell_ms_x1 + ns_to_ms(n * anc["put_byte_ns_10t"]), 2),
        "compose_core_ms_x1": ns_to_ms(n * anc["word_copy_chunk32_ns_10t"]),
        "apply_core_ms_x1": ns_to_ms(n * anc["word_copy_chunk32_ns_10t"]),
        "verdict": "REJECTED_TRANSCRIPT_HIDING (apparent fast apply hides full decode in constructor)",
    })

    # -----------------------------------------------------------------------
    # 2. C3_QuartetFree (QF3, 3 B) — AutoLifter + Morita M1 discovery vs R1 STOP
    # -----------------------------------------------------------------------
    # Price at THREE granularities: per-edge (m), per-band/put (puts), per-lane (16/blk)
    for g_label, count, build_ops_desc, build_ns, compose_ns in [
        (
            "per-edge (m=26.6M, mean 7.9 B)",
            m,
            "1 scan over 209.7 MB or per-visit combine",
            n * anc["est_rle1_fsm_byte_ns"] * 0.5,  # ~0.225 ns/B SIMD quartet check
            m * anc["est_qf3_combine_ns"],
        ),
        (
            "per-band/put (puts=1.65M, bottom-up during elim)",
            puts,
            "O(1) bottom-up QF3 combine at each WordIET.step put (zero byte scan!)",
            puts * anc["est_qf3_combine_ns"],
            puts * anc["est_qf3_combine_ns"],
        ),
        (
            "per-lane / 4 KiB tile (51,200 tiles across 233 blks)",
            n // 4096,
            "O(1) combine over band-level QF3 summaries along tile",
            (n // 4096) * anc["est_qf3_combine_ns"],
            (n // 4096) * anc["est_qf3_combine_ns"],
        ),
    ]:
        stor_kib = round(count * 3 / n_blks / 1024.0, 2)
        b_ms = ns_to_ms(build_ns)
        c_ms = ns_to_ms(compose_ns)
        # Max possible saving is skipping RLE1 quartet scan on the quartet-free fraction!
        # Wait: even at 100% skip, total RLE1 stage is only 3.631 ms core-ms x1!
        fits_rle_budget = (b_ms + c_ms) < rle1_budget_x1_ms
        candidates.append({
            "id": f"C3_QF3_3B__{g_label.split()[0]}",
            "consumer": "C3_QuartetFree",
            "origin": "NEW: AutoLifter (22-bit minimal) + Morita M1 literal WRI",
            "summary_bytes_per_seg": 3,
            "backing_storage_kib_per_blk": stor_kib,
            "backing_note": "Self-contained 3 B/seg (0 B external backing)",
            "granularity": g_label,
            "build_core_ms_x1": b_ms,
            "compose_core_ms_x1": c_ms,
            "max_rle1_stage_budget_x1_ms": round(rle1_budget_x1_ms, 3),
            "fits_rle1_budget": fits_rle_budget,
            "verdict": (
                "PLAUSIBLE_COARSE_SPAN (explains R1 per-visit STOP; clears budget ONLY at band/tile granularity, NOT per-edge)"
                if fits_rle_budget
                else "STOP_OVER_RLE1_BUDGET (confirms quantitatively why R1 per-visit certificates lost!)"
            ),
        })

    # -----------------------------------------------------------------------
    # 3. C4_RLE1Action: Direct Head-to-Head of FiveCase (52 B) vs TwoTrack (22 B) vs NEW Hybrid QF4+2T (4 B fast)
    # -----------------------------------------------------------------------
    # Compare across two realistic granularities:
    #   (A) Band/dictionary granularity (bands=827,858; puts=1,647,746 joins; >=98.5% QF!)
    #   (B) Per-edge granularity (m=26,567,581; >=99.95% QF!)
    #   (C) Super-segment / 1 KiB chunk granularity (K=204,783 chunks; ~94.3% QF by Poisson!)
    #   (D) Lane granularity (16 lanes/blk = 3,728 lanes; mean 3.23 runs/lane -> most lanes promote to 2T!)
    rle_granularities = [
        ("edge_m_26.6M", m, m, stats["qf_edge_frac_lower_bound"], n),
        ("band_puts_828K", bands, puts, stats["qf_band_frac_lower_bound"], put_bytes),
        ("chunk_1KiB_205K", n // 1024, n // 1024, stats["qf_poisson_by_stride_bytes"]["1024"], n),
        ("lane_16perblk_3.7K", n_blks * 16, n_blks * 16, stats["qf_poisson_by_stride_bytes"]["56250"], n),
    ]

    rle_comparison: List[Dict[str, Any]] = []
    for gname, n_segs, n_joins, qf_frac, scan_bytes in rle_granularities:
        non_qf_frac = 1.0 - qf_frac
        # 1. FiveCase (52 B/seg, 5 scans, 15 ns combine)
        fc_stor_kib = round(n_segs * 52 / n_blks / 1024.0, 2)
        fc_build_ms = ns_to_ms(scan_bytes * 5 * anc["est_rle1_fsm_byte_ns"])
        fc_comb_ms = ns_to_ms(n_joins * anc["est_fivecase_combine_ns"])

        # 2. TwoTrackNF (22 B/seg, 2 scans after head break, 6 ns combine)
        tt_stor_kib = round(n_segs * 22 / n_blks / 1024.0, 2)
        tt_build_ms = ns_to_ms(scan_bytes * 2 * anc["est_rle1_fsm_byte_ns"])
        tt_comb_ms = ns_to_ms(n_joins * anc["est_twotrack_combine_ns"])

        # 3. NEW Synthesized Hybrid QF4+2T:
        #    4 B inline per segment + 22 B cold fallback ONLY for non_qf_frac segments!
        #    Build: 1 scan on QF segments (or O(1) bottom-up during puts!), 2 scans ONLY on non-QF segments!
        #    Note for band_puts_828K: built bottom-up in O(1) per put (no extra byte scan at all!).
        hyb_avg_bytes = 4.0 + non_qf_frac * 22.0
        hyb_stor_kib = round(n_segs * hyb_avg_bytes / n_blks / 1024.0, 2)
        if gname == "band_puts_828K":
            hyb_build_ms = ns_to_ms(n_joins * (qf_frac * anc["est_qf4_combine_ns"] + non_qf_frac * anc["est_twotrack_combine_ns"]))
        else:
            hyb_build_ms = ns_to_ms(scan_bytes * (1.0 + non_qf_frac) * anc["est_rle1_fsm_byte_ns"])
        hyb_comb_ms = ns_to_ms(n_joins * (qf_frac * anc["est_qf4_combine_ns"] + non_qf_frac * anc["est_twotrack_combine_ns"]))

        rle_comparison.append({
            "granularity": gname,
            "n_segments_233blks": n_segs,
            "n_compositions_233blks": n_joins,
            "quartet_free_fraction": round(qf_frac, 5),
            "FiveCase_52B": {
                "storage_kib_per_blk": fc_stor_kib,
                "build_core_ms_x1_est": fc_build_ms,
                "compose_core_ms_x1_est": fc_comb_ms,
            },
            "TwoTrackNF_22B": {
                "storage_kib_per_blk": tt_stor_kib,
                "build_core_ms_x1_est": tt_build_ms,
                "compose_core_ms_x1_est": tt_comb_ms,
            },
            "Hybrid_QF4_2T_NEW": {
                "effective_bytes_per_seg": round(hyb_avg_bytes, 2),
                "storage_kib_per_blk": hyb_stor_kib,
                "build_core_ms_x1_est": hyb_build_ms,
                "compose_core_ms_x1_est": hyb_comb_ms,
                "storage_ratio_vs_TwoTrack": round(hyb_stor_kib / max(0.001, tt_stor_kib), 3),
                "storage_ratio_vs_FiveCase": round(hyb_stor_kib / max(0.001, fc_stor_kib), 3),
                "compose_speedup_vs_TwoTrack": round(tt_comb_ms / max(0.0001, hyb_comb_ms), 2),
            },
        })

    # -----------------------------------------------------------------------
    # 4. Decision Gate Summary (README §4 Decision rule!)
    # -----------------------------------------------------------------------
    decision = {
        "target_workload": "corpora/wikidata.bz2 (233 Open blocks, 209,697,662 B x1; 838.8 MB x4 at 10T)",
        "default_10t_block_parallel_verdict": (
            "DO_NOT_PROMOTE_TO_PRODUCTION: On the 10T block-parallel Open decoder, the entire "
            "RLE1 stage is only 14.523 active core-ms x4 (~1.45 ms wall) and already fused into "
            "L1 settle (0.095 ns/B with CRC). No per-edge summary (even 3 B QF3 or 4 B QF4) "
            "clears the 3.631 ms x1 RLE1 budget at m=26.6M edges, and no C1 tour-recipe summary "
            "eliminates the m dependent chase hops without paying O(m) chase or O(n) copy in construction."
        ),
        "intra_block_parallel_and_library_verdict": (
            "STRICT_ALGORITHMIC_ADVANCE: Hybrid(QF4 | TwoTrackNF) strictly dominates existing "
            "atlas RLE1 monoids (FiveCase 52 B, TwoTrackNF 22 B) wherever segment granularity has "
            "high quartet-free fraction (<= ~4 KiB: 828K bands, 1 KiB chunks, elimination DAG puts): "
            "5.1x–5.5x smaller storage than TwoTrackNF (12x–13x smaller than FiveCase), 1-scan or "
            "O(1) bottom-up construction, and ~2.9x faster composition, with O(1) lossless promotion "
            "to TwoTrackNF when seams cross into the <1.5% quartet regime (or coarse 56 KiB lanes)."
        ),
        "r1_retrospective_explanation": (
            "Explains frontier/atlas/products/2026-12-20-carried-facts.md §R1 STOP from first "
            "principles: per-visit masks pay O(m) dispatch against a 3.631 ms x1 RLE1 ceiling, "
            "whereas AutoLifter+Morita QF3 (3 B/seg) composes across arbitrary multi-word spans "
            "with zero per-visit mask at band/tile granularity (<= 4.1 ms x1 bottom-up on puts, "
            "0.08 ms x1 at 4 KiB tiles)."
        ),
    }

    return {
        "wikidata_233_open_stats": stats,
        "i9_anchors_and_estimates": anc,
        "candidates": candidates,
        "rle1_monoid_granularity_comparison": rle_comparison,
        "decision_gate": decision,
    }


if __name__ == "__main__":
    out_dir = Path(__file__).resolve().parent / "results" / "iter3_pricing"
    out_dir.mkdir(parents=True, exist_ok=True)
    report = price_all_candidates()
    (out_dir / "pricing_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("=== ITERATION 3 PRICING & ATLAS COMPARISON (233 OPEN WIKIDATA BLOCKS) ===")
    print("\n--- RLE1 Monoid Comparison Across Granularities ---")
    for row in report["rle1_monoid_granularity_comparison"]:
        h = row["Hybrid_QF4_2T_NEW"]
        t = row["TwoTrackNF_22B"]
        f = row["FiveCase_52B"]
        print(
            f"  {row['granularity']:20s} | QF={row['quartet_free_fraction']*100:6.2f}% | "
            f"Storage KiB/blk: 5C={f['storage_kib_per_blk']:7.2f}, 2T={t['storage_kib_per_blk']:7.2f}, "
            f"Hybrid={h['storage_kib_per_blk']:7.2f} ({h['storage_ratio_vs_TwoTrack']:.2f}x 2T) | "
            f"Compose ms x1: 5C={f['compose_core_ms_x1_est']:6.2f}, 2T={t['compose_core_ms_x1_est']:6.2f}, "
            f"Hybrid={h['compose_core_ms_x1_est']:6.2f} ({h['compose_speedup_vs_TwoTrack']}x faster)"
        )
    print("\n--- Decision Gate ---")
    for k, v in report["decision_gate"].items():
        print(f"  {k}: {v}")
