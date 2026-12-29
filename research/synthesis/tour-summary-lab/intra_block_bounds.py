"""Iteration 6 — Intra-Block Parallel Decoder Organizations & Realistic End-to-End Upper Bounds.

Anchored to mibz2 v0.5.40 measurements (`research/cost-map/results/release-prices.json`,
`i9-prices.json`, `block-costs.tsv`, `all-corpora-blocks.tsv`), prior cut-cocycle/band
research (`cut-cocycle-decoder`, `in-block-cut-glue-species`, `labelled-band-composition`),
and `Hybrid(QF4 | TwoTrackNF)` (`research/tour-summary-synthesis-lab@cfba8ab`).

Establishes honest, fully-charged end-to-end upper bounds BEFORE implementing any prototype:
  - Separately charges: serial Amdahl floor, parallelizable work, summary construction,
    composition/folding, live storage & L1d/L3 residency, memory movement/staging copy,
    thread synchronization (spin-pool barriers), seam repair, and C5 truncation/periodic
    wraparound (`r0 > 0`, `cycle_raw_len < n`, `take n`, `RunUnfinished`).
  - Explicitly separates gain from cut-cocycle parallelism (`TwoTrackNF`) from the
    incremental leverage specifically enabled by `Hybrid(QF4 | TwoTrackNF)` and O(1) promotion.
  - Enforces a frozen pre-implementation screening gate (>= 15% E2E wall reduction on a real
    critical path vs strongest 0.5.40 baseline) before writing any Rust prototype.
"""

from __future__ import annotations

import bz2
import csv
import json
import math
import os
from pathlib import Path
from typing import Any, Dict, List


REPO_ROOT = Path(__file__).resolve().parents[3]
BLOCK_COSTS_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "block-costs.tsv"
ALL_CORPORA_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "all-corpora-blocks.tsv"
I9_PRICES_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "i9-prices.json"
RELEASE_PRICES_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "release-prices.json"


# Frozen pre-implementation decision gate (written before running any Rust prototype).
MIN_E2E_WALL_REDUCTION_PCT = 15.0  # Must clear >= 15% E2E wall reduction on its target critical path


def load_v0540_anchors() -> Dict[str, Any]:
    """Load exact v0.5.35/v0.5.40 i9 stage timings and block counts."""
    rp = json.loads(RELEASE_PRICES_PATH.read_text())
    ip = json.loads(I9_PRICES_PATH.read_text())

    with BLOCK_COSTS_PATH.open() as f:
        open_rows = [r for r in csv.DictReader(f, delimiter="\t") if r["is_open"] == "1"]
    assert len(open_rows) == 233

    n_blks = len(open_rows)
    n_bytes = sum(int(r["n"]) for r in open_rows)
    m_rows = sum(int(r["m"]) for r in open_rows)
    bands = sum(int(r["bands"]) for r in open_rows)
    puts = sum(int(r["puts"]) for r in open_rows)
    put_bytes = sum(int(r["put_bytes"]) for r in open_rows)
    rle1_runs = sum(int(r["rle1_runs"]) for r in open_rows)

    # Exact per-block Jensen-corrected Poisson QF rate across candidate anchor counts N:
    # (N=96 is 0.5.40 out_tail_tour's exact anchor count!)
    qf_by_anchors = {}
    for n_anc in (16, 32, 64, 96, 128, 256, 450):
        vals = [math.exp(-(int(r["rle1_runs"]) / n_anc)) for r in open_rows]
        qf_by_anchors[str(n_anc)] = {
            "mean_seg_bytes": round(n_bytes / n_blks / n_anc, 1),
            "jensen_qf_frac": round(sum(vals) / len(vals), 5),
            "min_block_qf_frac": round(min(vals), 5),
            "median_block_qf_frac": round(sorted(vals)[len(vals) // 2], 5),
        }

    # v0.5.35..0.5.40 par_fused 10T stage CPU breakdown on Wikidata x4 (932 Open blocks):
    pf = rp["par_fused_stages"]["stage_cpu_ms_x4"]
    # Convert ms_x4 (932 blocks) to us/block (active core-us at 4.88 GHz i9-10900K):
    per_blk_us = {k: v * 1000.0 / 932.0 for k, v in pf.items()}
    # Note: 0.5.39 fused MTF+Pass1 cut 1T streaming by ~6.5% (~55 us/blk off mtf_rle2+pass1).
    # We report BOTH exact measured 0.5.35 par_fused (1146.7 us/blk ex-magic) AND
    # 0.5.39/0.5.40 fused-MTF-Pass1 estimate (1092 us/blk ex-magic).
    total_blk_us_measured = sum(v for k, v in per_blk_us.items() if k != "magic_scan")
    mtf_pass1_0540_saving_us = 55.0  # conservative 0.5.39 fused pass1 credit

    return {
        "open_blocks_x1": n_blks,
        "mean_n_bytes": n_bytes / n_blks,
        "mean_m_rows": m_rows / n_blks,
        "mean_bands": bands / n_blks,
        "mean_puts": puts / n_blks,
        "mean_put_bytes": put_bytes / n_blks,
        "mean_rle1_runs": rle1_runs / n_blks,
        "qf_by_anchors_233_wikidata": qf_by_anchors,
        "par_fused_10t_wall_ms_x4": rp["par_fused_stages"]["wall_ms_x4"],
        "sstar_10t_wall_ms_x4": rp["boundaries"]["par_fused_engine_x4_10t"]["ms"],
        "decode_parallel_0540_wall_ms_x4_est": round(137.843 * 0.927, 2),  # 0.5.40 0.927x of 0.5.35/0.5.39
        "per_blk_us_measured_par_fused": {k: round(v, 2) for k, v in per_blk_us.items()},
        "total_blk_us_ex_magic_measured": round(total_blk_us_measured, 2),
        "total_blk_us_ex_magic_0540_est": round(total_blk_us_measured - mtf_pass1_0540_saving_us, 2),
        "i9_rle1_stage_ms_x1": 14.523 / 4.0,
        "i9_settle_ns_per_byte": ip["atlas_primitives"]["settle_l1_byte"]["ns_10t"],
        "i9_rand_hop_l2_ns": ip["atlas_primitives"]["rand_hop_mlp_open_l2"]["ns_10t"],
    }


def measure_local_corpora_clustering() -> Dict[str, Any]:
    """Measure exact pre-RLE1 spatial quartet clustering on available local .bz2 corpora."""
    corpora = [
        ("text", REPO_ROOT / "research/composition-probes/zero-memset-u9u10-i9/corpora/text.bz2"),
        ("runs", REPO_ROOT / "research/composition-probes/zero-memset-u9u10-i9/corpora/runs.bz2"),
        ("pattern", REPO_ROOT / "research/composition-probes/forward-slot4-parity-rescue-i9/corpora/pattern.bz2"),
        ("records", REPO_ROOT / "research/pooled-division/corpora/records.bz2"),
        ("random", REPO_ROOT / "research/pooled-division/corpora/random.bz2"),
    ]
    out: Dict[str, Any] = {}
    for name, path in corpora:
        if not path.exists():
            continue
        raw = bz2.decompress(path.read_bytes())[:3_600_000]
        # Exact canonical bzip2 RLE1 encoding to recover pre-RLE1 byte stream & quartet positions
        pre = bytearray()
        qpos: List[int] = []
        i = 0
        n = len(raw)
        while i < n:
            c = raw[i]
            j = i + 1
            while j < n and raw[j] == c and (j - i) < 255:
                j += 1
            rlen = j - i
            if rlen >= 4:
                qpos.append(len(pre))
                pre.extend((c, c, c, c, rlen - 4))
            else:
                pre.extend(raw[i:j])
            i = j
        n_pre = len(pre)
        rate = len(qpos) / max(1, n_pre)
        by_stride = {}
        for stride in (1024, 4096, 9375, 14062, 28125, 56250):
            n_chunks = max(1, (n_pre + stride - 1) // stride)
            dirty = set()
            for pos in qpos:
                dirty.add(pos // stride)
                if pos + 3 < n_pre:
                    dirty.add((pos + 3) // stride)
            actual_qf = 1.0 - len(dirty) / n_chunks
            pois_qf = math.exp(-rate * stride)
            by_stride[str(stride)] = {
                "actual_qf_frac": round(actual_qf, 5),
                "poisson_qf_frac": round(pois_qf, 5),
            }
        out[name] = {
            "sample_decoded_bytes": len(raw),
            "sample_pre_rle1_bytes": n_pre,
            "quartets": len(qpos),
            "quartets_per_900k": round(len(qpos) * 900_000.0 / max(1, n_pre), 1),
            "by_stride_bytes": by_stride,
        }
    return out


def evaluate_organizations(anchors: Dict[str, Any]) -> List[Dict[str, Any]]:
    """Derive fully-charged end-to-end upper bounds for 7 intra-block parallel organizations."""
    u = anchors["per_blk_us_measured_par_fused"]
    # Per-block i9 Open baseline (1 core, v0.5.35 par_fused measured, ex-magic):
    t_huff = u["huffman_scan"]          # 149.5 us
    t_mtf_p1 = u["mtf_rle2"] + u["pass1"]  # 281.9 us (unfused); ~227 us in 0.5.39+
    t_ind = u["induction"]              # 205.4 us
    t_wire = u["wiring"]                # 59.4 us
    t_chase = u["chase_or_walk"]        # 163.4 us
    t_spell = u["spell_settle"]         # 259.3 us
    t_other = u["other_overhead"]       # 26.3 us
    t_blk_1t = t_huff + t_mtf_p1 + t_ind + t_wire + t_chase + t_spell + t_other  # 1145.2 us
    t_serial_base = t_huff + t_mtf_p1 + t_ind + t_other  # 663.1 us (57.9%)
    # With 0.5.39 fused MTF+Pass1 (-55 us):
    t_blk_0540 = t_blk_1t - 55.0        # 1090.2 us
    t_serial_0540 = t_serial_base - 55.0  # 608.1 us (55.8%)

    # Shared physical overhead parameters (i9-10900K, conservative honest charges):
    # - Persistent spin-pool barrier (src/coop.rs SPINS=2000): ~4 us per barrier at K=4, ~6 us at K=8
    # - Parallel 900 KiB L3-hot copy (staging -> contiguous out): ~35 GB/s aggregate at K=4 (~26 us),
    #   ~45 GB/s at K=8 (~20 us); CPU cost ~100 us across cores.
    # - O(N=96) cycle trace + Hybrid(QF4|2T) prefix + CRC-32 GF(2) combine + <1 seam repair: ~3.5 us serial.
    # - Dynamic work-stealing load imbalance across N=96 segments (mean 12..24 segs/thread): 1.05x at K=4, 1.10x at K=8.
    mean_m = anchors["mean_m_rows"]        # 114,024 rows/blk
    mean_bands = anchors["mean_bands"]     # 3,553 bands/blk
    mean_n = anchors["mean_n_bytes"]       # 899,990 B/blk
    qf_96 = anchors["qf_by_anchors_233_wikidata"]["96"]["jensen_qf_frac"]  # ~0.69

    orgs: List[Dict[str, Any]] = []

    # ------------------------------------------------------------------
    # Org 0: Rejected Foil — Drop-in substitution into fused serial RLE1
    # ------------------------------------------------------------------
    orgs.append({
        "id": "Org0_SerialRLE1Subst",
        "name": "Drop-in Hybrid(QF4|2T) substitution into existing serial fused RLE1",
        "regime": "Multi-block 10T Open (Wikidata x4) & Single-block 1T Open",
        "target_critical_path": "None (RLE1 is 15.6 us/blk = 1.4% of block, already fused in L1 settle)",
        "hybrid_qf4_role": "None — adds construction/compose work against a 15.6 us/blk ceiling",
        "charges": {
            "construction_us_cpu": 19.2,   # 4.47 ms x1 / 233 blks (band puts)
            "compose_us_cpu": 14.5,        # 3.39 ms x1 / 233 blks
            "live_storage_kib_per_blk": 14.7,
            "movement_us_wall": 0.0,
            "sync_us_wall": 0.0,
        },
        "e2e_upper_bound": {
            "baseline_ms": 99.10,
            "max_saving_ms": 0.36,         # 3.631 ms x1 / 10 cores (if RLE1 became 0 ns!)
            "max_reduction_pct": 0.36,
            "net_predicted_change_pct": +1.2,  # net LOSS after charging build+compose
        },
        "gate_verdict": "REJECTED_PRE_IMPL",
        "reason": "Measured RLE1 ceiling (14.5 ms core-ms x4 = 1.45 ms wall at 10T, 15.6 us/blk) is far below 15% gate and excluded by prompt.",
    })

    # ------------------------------------------------------------------
    # Org 1: Multi-block (B=932 >> P=10) Intra-Block Cut-Glue on Wikidata x4
    # ------------------------------------------------------------------
    last_blk_par_ms = (t_wire + t_chase + t_spell) / 1000.0  # 0.482 ms
    tail_saving_ideal_ms = last_blk_par_ms * (9.0 / 10.0)    # 0.434 ms
    orgs.append({
        "id": "Org1_MultiBlock_10T_CutGlue",
        "name": "Intra-block cut-glue on multi-block Wikidata x4 (932 blocks, 10 cores)",
        "regime": "Multi-block throughput (B=932 >> P=10), par_fused (99.1 ms) & decode_parallel (127.8 ms)",
        "target_critical_path": "Only the final tail-drain block (steady-state 10x1 already fits 15.5 MiB < 20 MiB L3, tail_factor=0.998)",
        "hybrid_qf4_role": "Enables parallel spell_settle on tail block; steady-state team-splitting strictly increases total CPU work",
        "charges": {
            "steady_state_cpu_overhead_pct": "+8%..+18% (barriers + cross-core edges/words traffic + glue/copy)",
            "tail_drain_sync_glue_us": 20.0,
            "live_storage_delta_kib": "+900 KiB staging (or +15 KiB word dict)",
        },
        "e2e_upper_bound": {
            "baseline_par_fused_ms": 99.10,
            "baseline_decode_parallel_0540_ms": anchors["decode_parallel_0540_wall_ms_x4_est"],
            "tail_drain_ideal_saving_ms": round(tail_saving_ideal_ms, 3),
            "tail_drain_net_saving_ms": round(tail_saving_ideal_ms - 0.04, 3),
            "max_reduction_pct_par_fused": round(tail_saving_ideal_ms / 99.10 * 100.0, 2),
            "max_reduction_pct_decode_parallel": round(tail_saving_ideal_ms / anchors["decode_parallel_0540_wall_ms_x4_est"] * 100.0, 2),
        },
        "gate_verdict": "REJECTED_PRE_IMPL",
        "reason": "Updated 0.5.40 ceiling on B=932 multi-block Wikidata x4 is <= 0.43 ms (0.44% of par_fused, 0.34% of decode_parallel) — far below 15% gate. Confirms and sharpens in-block-cut-glue-species (0.71 ms -> 0.43 ms).",
    })

    # ------------------------------------------------------------------
    # Org 2: OpenPar-DirectFold (Band-Dict Hybrid(QF4|2T) Fold During Chase -> Zero-Staging Direct Spell)
    # ------------------------------------------------------------------
    # Key mechanism:
    #   1. Precompute 4-byte Hybrid(QF4|2T) for each of ~3,553 unique words -> 15.0 KiB (L1d-resident!
    #      vs 55.5 KiB for TwoTrackNF which spills 32 KiB L1d, and 111 KiB for FiveCase!).
    #   2. K threads chase N=96 anchors in parallel, writing u16 code pages (228 KiB) AND folding
    #      acc = hybrid_compose(acc, word_summary[code]) per row (m=114,024 rows).
    #   3. O(N=96) trace + prefix fold gives EXACT entering RLE1 state & EXACT final output offset
    #      out_off[0..96] + exact total_out_len (with C5 truncation & O(log q) periodic wraparound).
    #   4. K threads spell directly from u16 code pages into non-overlapping final &mut out[out_off[i]..],
    #      ZERO staging buffer, ZERO final memcpy, ZERO head-repair pass!
    word_build_cpu_us = 15.0  # 3,553 words, ~4 ns/word (single scan over 141 KiB unique put_bytes, parallelizable /K)
    # Fold cost: 114,024 rows * 1.5 ns/row (optimistic, 50% hidden behind chase L2/L3 latency) to 2.0 ns/row (conservative)
    fold_cpu_us_opt = mean_m * 0.0010   # 114 us (with latency hiding)
    fold_cpu_us_cons = mean_m * 0.0020  # 228 us (fully exposed)

    def eval_open_par(k: int, include_par_wiring: bool, fold_cpu_us: float, copy_wall_us: float,
                      code_page_saving_cpu_us: float, sync_barriers: int, imb: float) -> Dict[str, Any]:
        par_base = (t_wire if include_par_wiring else 0.0) + t_chase + t_spell
        ser_base = t_serial_0540 + (0.0 if include_par_wiring else t_wire)
        sync_us = sync_barriers * (4.0 if k <= 4 else 6.0)
        glue_us = 3.5  # O(N=96) cycle trace + prefix + CRC combine
        par_work_cpu = par_base + fold_cpu_us - code_page_saving_cpu_us
        par_wall = (par_work_cpu / k) * imb + copy_wall_us + sync_us + glue_us
        e2e_wall = ser_base + par_wall
        post_ind_base = t_wire + t_chase + t_spell  # 482.1 us
        post_ind_wall = (0.0 if include_par_wiring else t_wire) + par_wall
        return {
            "K": k,
            "serial_floor_us": round(ser_base, 1),
            "parallel_phase_us": round(par_wall, 1),
            "e2e_wall_us": round(e2e_wall, 1),
            "e2e_speedup": round(t_blk_0540 / e2e_wall, 3),
            "e2e_reduction_pct": round((1.0 - e2e_wall / t_blk_0540) * 100.0, 2),
            "post_induction_speedup": round(post_ind_base / post_ind_wall, 3),
            "post_induction_reduction_pct": round((1.0 - post_ind_wall / post_ind_base) * 100.0, 2),
        }

    org2_k4_opt = eval_open_par(4, True, word_build_cpu_us + fold_cpu_us_opt, 0.0, 0.0, 3, 1.05)
    org2_k4_cons = eval_open_par(4, True, word_build_cpu_us + fold_cpu_us_cons, 0.0, 0.0, 3, 1.05)
    org2_k8_opt = eval_open_par(8, True, word_build_cpu_us + fold_cpu_us_opt, 0.0, 0.0, 3, 1.10)
    org2_k8_cons = eval_open_par(8, True, word_build_cpu_us + fold_cpu_us_cons, 0.0, 0.0, 3, 1.10)
    org2_k4_nowire = eval_open_par(4, False, word_build_cpu_us + fold_cpu_us_cons, 0.0, 0.0, 2, 1.05)

    orgs.append({
        "id": "Org2_OpenPar_DirectFold",
        "name": "Intra-Block Parallel Open: L1d Word-Dict Hybrid(QF4|2T) Fold During Chase -> Zero-Staging Direct-to-Out Parallel Spell",
        "regime": "Single-block & few-block Open latency (B < P, e.g. 1-4 Wikidata blocks on 4-10 cores; 0.5.40 runs 1T/block)",
        "target_critical_path": "Post-induction Open back half (wiring 59 us + chase 163 us + spell_settle 259 us = 482 us = 44.2% of 0.5.40 block)",
        "hybrid_qf4_role": (
            "ESSENTIAL FOR L1d RESIDENCY: 3,553 word summaries fit in 15.0 KiB (half of 32 KiB L1d!) via 28-bit QF4 "
            "(98.55% QF) + O(1) cold TwoTrackNF promotion; plain TwoTrackNF needs 55.5 KiB (spills L1d), FiveCase 111 KiB. "
            "Eliminates the 900 KiB staging buffer and 900 KiB copy completely, and gives exact total post-RLE1 block length "
            "before spelling with zero refusals (generalizing interval_rle.rs to arbitrary RLE1 runs & short cycles)."
        ),
        "c5_spelling_truncation": (
            "Exact: u16 code pages retain TokenSeq spelling recipe; QF4/2T tracks raw_len; short cycles (cycle_raw_len < n) "
            "compose via O(log q) Hybrid powering and clip only the single boundary segment at byte rem; r0 > 0 clips segment 0."
        ),
        "charges": {
            "word_dict_build_us_cpu": word_build_cpu_us,
            "edge_fold_us_cpu_range": [round(fold_cpu_us_opt, 1), round(fold_cpu_us_cons, 1)],
            "live_storage_kib": {
                "word_hybrid_l1d": 15.0,
                "u16_code_pages": 228.0,
                "staging_buffer": 0.0,
                "total_extra_vs_0540": 15.0,
            },
            "movement_bytes_per_blk_kib": 1356,  # 228 W + 228 R code pages + 900 W direct final out (same as 0.5.40!)
            "sync_barriers": "2 (chase, spell) or 3 (wire, chase, spell)",
        },
        "e2e_upper_bound": {
            "baseline_1blk_0540_us": round(t_blk_0540, 1),
            "K4_optimistic": org2_k4_opt,
            "K4_conservative": org2_k4_cons,
            "K4_chase_spell_only_conservative": org2_k4_nowire,
            "K8_optimistic": org2_k8_opt,
            "K8_conservative": org2_k8_cons,
        },
        "gate_verdict": "PASS_TO_PROTOTYPE" if org2_k4_cons["e2e_reduction_pct"] >= MIN_E2E_WALL_REDUCTION_PCT else "REJECTED_PRE_IMPL",
        "reason": (
            f"Clears >=15% gate even conservatively: K=4 E2E -{org2_k4_cons['e2e_reduction_pct']:.1f}%..-{org2_k4_opt['e2e_reduction_pct']:.1f}% "
            f"(-{org2_k4_nowire['e2e_reduction_pct']:.1f}% without parallel wiring), K=8 E2E -{org2_k8_cons['e2e_reduction_pct']:.1f}%..-{org2_k8_opt['e2e_reduction_pct']:.1f}%, "
            f"post-induction speedup {org2_k4_cons['post_induction_speedup']:.2f}x-{org2_k8_opt['post_induction_speedup']:.2f}x. "
            "Must VM-screen against Org3A (FusedSpec) to test whether 114K edge folds beat a 900 KiB parallel copy!"
        ),
    })

    # ------------------------------------------------------------------
    # Org 3A: OpenPar-FusedSpec-Contig (Fused Chase+Spell+O(1) Hybrid(QF4|2T) + Parallel Copy)
    # ------------------------------------------------------------------
    # Key mechanism:
    #   1. ZERO word-dict summary pre-build (0 us, 0 B L1d)!
    #   2. K threads claim anchors from N=96 in small MLP batches (L=4..8 segments = 10-19 KiB u16
    #      codes, 100% L1d-resident!), chase each segment and IMMEDIATELY spell + AVX2 find_runs +
    #      PCLMULQDQ crc0 into per-segment staging buffers -> eliminates 456 KiB code-page L2/L3 traffic!
    #   3. On the ~69% (Wikidata N=96) quartet-free segments, AVX2 find_runs sees 0 quartets:
    #      zero RLE1 expansion AND O(1) 6-byte QF4 construction (~5 ns, zero second track!).
    #      On quartet-bearing segments, build TwoTrackNF up to sync point sigma (~3.35 B) + retain head[..sigma].
    #   4. O(N=96) cycle trace + Hybrid(QF4|2T) prefix + O(1) seam promotion + repair <1 head/blk (~3.5 us).
    #   5. K threads copy expanded segments in parallel into final contiguous &mut out[out_off[i]..] (~25 us wall).
    code_page_traffic_save_us = 20.0  # saves 228 KiB W + 228 KiB R of u16 code pages from L2/L3
    org3a_k4 = eval_open_par(4, True, 0.0, 26.0, code_page_traffic_save_us, 3, 1.05)
    org3a_k4_nowire = eval_open_par(4, False, 0.0, 26.0, code_page_traffic_save_us, 2, 1.05)
    org3a_k8 = eval_open_par(8, True, 0.0, 20.0, code_page_traffic_save_us, 3, 1.10)

    orgs.append({
        "id": "Org3A_OpenPar_FusedSpec_Contig",
        "name": "Intra-Block Parallel Open: Fused L1d-Hot Chase+Speculative Spell+Zero-Scan Hybrid(QF4|2T) + Parallel Contiguous Copy",
        "regime": "Single-block & few-block Open latency (contiguous output API: decode_parallel / decompress)",
        "target_critical_path": "Post-induction Open back half (wiring + chase + spell_settle = 482 us = 44.2% of 0.5.40 block)",
        "hybrid_qf4_role": (
            "Zero-scan O(1) summary construction on the ~69% quartet-free segments (6 byte loads after AVX2 find_runs, "
            "skipping Track B completely and skipping RLE1 expansion), with O(1) lossless seam promotion when tail1==head2 "
            "& t1+h2>=4. Note honestly: at N=96 segments, storage savings vs plain TwoTrackNF is small (0.8 vs 1.5 KiB); "
            "the win here is zero-fold, single-pass L1d-hot fusion + O(1) QF4 construction/seam check."
        ),
        "c5_spelling_truncation": (
            "Exact with ZERO 228 KiB code-page retention: edges[0..m] stays read-only until after cycle trace, so on the "
            "rare short-cycle / r0 > 0 case (cycle_raw_len != n), only the single boundary segment is re-walked from its "
            "anchor_row[seg] (~1.7 us) and clipped at exact byte rem; O(log q) Hybrid powering handles repeat_cycle."
        ),
        "charges": {
            "word_dict_build_us_cpu": 0.0,
            "edge_fold_us_cpu": 0.0,
            "summary_build_96_segs_us_cpu": 1.5,
            "live_storage_kib": {
                "summaries_and_heads": 2.0,
                "l1d_local_code_bufs_per_thread": 16.0,
                "staging_buffers_total": 900.0,
            },
            "movement_bytes_per_blk_kib": 2700,  # 900 W staging + 900 R staging + 900 W final out
            "parallel_copy_wall_us": {"K4": 26.0, "K8": 20.0},
            "sync_barriers": "2 (fused chase+spell, parallel copy) or 3 (with wiring)",
        },
        "e2e_upper_bound": {
            "baseline_1blk_0540_us": round(t_blk_0540, 1),
            "K4_with_par_wiring": org3a_k4,
            "K4_chase_spell_only": org3a_k4_nowire,
            "K8_with_par_wiring": org3a_k8,
        },
        "gate_verdict": "PASS_TO_PROTOTYPE" if org3a_k4["e2e_reduction_pct"] >= MIN_E2E_WALL_REDUCTION_PCT else "REJECTED_PRE_IMPL",
        "reason": (
            f"Strongest contiguous single-block Open bound: K=4 E2E -{org3a_k4['e2e_reduction_pct']:.1f}% "
            f"(-{org3a_k4_nowire['e2e_reduction_pct']:.1f}% without parallel wiring), K=8 E2E -{org3a_k8['e2e_reduction_pct']:.1f}%, "
            f"post-induction speedup {org3a_k4['post_induction_speedup']:.2f}x (K=4) to {org3a_k8['post_induction_speedup']:.2f}x (K=8). "
            "Strictly beats Org2's conservative bound by trading 114K edge folds (114-228 us CPU) for one L3-hot parallel copy (20-26 us wall)."
        ),
    })

    # ------------------------------------------------------------------
    # Org 3B: OpenPar-FusedSpec-Vectored (Zero-Copy Chunked/Vectored Delivery)
    # ------------------------------------------------------------------
    org3b_k4 = eval_open_par(4, True, 0.0, 0.0, code_page_traffic_save_us, 2, 1.05)
    org3b_k8 = eval_open_par(8, True, 0.0, 0.0, code_page_traffic_save_us, 2, 1.10)
    orgs.append({
        "id": "Org3B_OpenPar_FusedSpec_Vectored",
        "name": "Intra-Block Parallel Open: Fused L1d-Hot Chase+Speculative Spell+Hybrid(QF4|2T) -> Zero-Copy Vectored Delivery",
        "regime": "Single-block & few-block Open streaming/vectored readers (BzReader / fill_buf / IoSlice)",
        "target_critical_path": "Post-induction Open back half (482 us = 44.2% of 0.5.40 block) with ZERO final memcpy",
        "hybrid_qf4_role": "Same as Org3A, plus vectored slice metadata exposes exact per-segment post-RLE1 slices without copying",
        "charges": {
            "movement_bytes_per_blk_kib": 900,  # Strictly LESS than 0.5.40 out_tail_tour's 1,356 KiB!
            "parallel_copy_wall_us": 0.0,
            "sync_barriers": "1 (chase+spell) or 2 (with wiring)",
        },
        "e2e_upper_bound": {
            "baseline_1blk_0540_us": round(t_blk_0540, 1),
            "K4_with_par_wiring": org3b_k4,
            "K8_with_par_wiring": org3b_k8,
        },
        "gate_verdict": "PASS_TO_PROTOTYPE",
        "reason": (
            f"Best overall Open latency bound: K=4 E2E -{org3b_k4['e2e_reduction_pct']:.1f}%, "
            f"K=8 E2E -{org3b_k8['e2e_reduction_pct']:.1f}%, total traffic 900 KiB vs 1,356 KiB (0.5.40)."
        ),
    })

    # ------------------------------------------------------------------
    # Org 4: Band-Level Composition Without Row Chase (Mathematically Obstructed)
    # ------------------------------------------------------------------
    orgs.append({
        "id": "Org4_BandLevelComposition_NoChase",
        "name": "Band-level Hybrid(QF4|2T) interval-exchange powering to bypass row chase",
        "regime": "Any Open block",
        "target_critical_path": "Would attempt to shorten chase (163 us) + spell_settle (259 us)",
        "hybrid_qf4_role": "Attempted band-labelled interval powering with 15 KiB L1d band summaries",
        "charges": {
            "band_count_after_k_steps": "B_k <= min(m, 1 + k*(B_1 - 1)); at B_1=3,553, k=32 saturates m=114,024!",
        },
        "e2e_upper_bound": {
            "max_reduction_pct": 0.0,
            "obstruction": "PROVED OBSTRUCTED by labelled-band-composition power fragmentation + cycle-position blindness before chase.",
        },
        "gate_verdict": "REJECTED_PRE_IMPL",
        "reason": "Proved mathematically obstructed: composing 3,553 bands fragments to O(m) rows within ~32 steps, and anchor-segment membership is unknown prior to chasing edges.",
    })

    # ------------------------------------------------------------------
    # Org 5: Non-Open Cooperative<K> + Fused Parallel SIMD RLE1+CRC+Hybrid(QF4|2T)
    # ------------------------------------------------------------------
    # Anchored to cooperative-decoder-dissection.md (4 full blocks of text, Xeon VM native):
    #   1T Segmented text (4 blks) = 28.77 ms
    #   Cooperative k=2 text (4 blks) = 25.64 ms:
    #     serial huff(4.88) + front(4.06) + cuts(2.16) = 11.10 ms
    #     parallel build(3.58) + walk(5.86) + wset(0.17) = 9.61 ms
    #     SERIAL assemble(0.80) + rle+crc(4.13) = 4.93 ms (19.2% of k=2 wall!)
    #   At k=4 on 4 cores (scaled from k=1 build=5.78, walk=11.76):
    #     Current Coop k=4: serial 11.10 + par(17.54/4 * 1.1 = 4.82) + SERIAL asm+rle+crc(4.93) = 20.85 ms
    #     With Org5 (parallel fused SIMD rev+RLE1+crc0+Hybrid + par copy):
    #       asm+rle+crc drops from 4.93 ms serial -> ~(4.93 * 0.85 / 4) + 0.35 copy/sync = 1.40 ms!
    #       New k=4 wall = 11.10 + 4.82 + 1.40 = 17.32 ms (-16.9% vs Coop k=4; -39.8% vs 1T Segmented 28.77 ms!)
    #   Honest caveat: on text (194K RLE1 runs), Actual_QF% at 14-28 KiB segments is 0.00% (100% TwoTrackNF);
    #     on pattern/records/random, Actual_QF% is 95-100% (QF4 fast path), where rle+crc is small (1.2-3.5%).
    coop_k2_text_base = 25.64
    coop_k2_text_org5 = 11.10 + 9.61 + (4.93 * 0.85 / 2.0 + 0.25)  # 23.06 ms (-10.1% vs k=2, -19.8% vs 1T Seg)
    coop_k4_text_base = 11.10 + (5.78 + 11.76) / 4.0 * 1.10 + 4.93  # 20.85 ms
    coop_k4_text_org5 = 11.10 + (5.78 + 11.76) / 4.0 * 1.10 + (4.93 * 0.85 / 4.0 + 0.35)  # 17.32 ms
    orgs.append({
        "id": "Org5_CoopNonOpen_CutCocycle",
        "name": "Intra-Block Parallel Non-Open (Cooperative<K>): Fused L2-Hot SIMD Reverse+RLE1+CRC0+Hybrid(QF4|2T) + Parallel Placement",
        "regime": "Single-block & few-block Non-Open (text, runs, enwiki, pattern, records, random on K=2..8 cores)",
        "target_critical_path": "Serial assemble + RLE1 + CRC finish in src/coop.rs (19.2% of text k=2 wall, ~23.6% of text k=4 wall; >50% on runs!)",
        "hybrid_qf4_role": (
            "HONEST REGIME SPLIT: Cut-cocycle monoid unlocks parallel SIMD RLE1+CRC+placement across all M=32..64 "
            "walk_room segments. On pattern/records/random, 95-100% stay QF4 (zero-scan 6B summary + zero expansion); "
            "on text/runs (Actual_QF%=0.0% at 14-28 KiB), 100% promote to TwoTrackNF (paying only Track B up to sigma~3.35 B). "
            "So the speedup on text/runs comes from cut-cocycle TwoTrackNF + SIMD L2-hot fusion, while Hybrid(QF4|2T) "
            "preserves zero-overhead fast path on clean non-Open corpora."
        ),
        "charges": {
            "summary_storage_64_segs_kib": 1.0,
            "sync_barriers": "0 extra barriers (rides existing walk_room barrier + 1 parallel copy barrier)",
            "head_repair_rate_text": "~11.8% of 64 segments (~7.5 heads * 3.35 B = ~25 B repaired!)",
        },
        "e2e_upper_bound": {
            "text_4blk_1T_Segmented_ms": 28.77,
            "text_4blk_CoopK2_base_ms": coop_k2_text_base,
            "text_4blk_CoopK2_org5_ms": round(coop_k2_text_org5, 2),
            "text_4blk_CoopK2_reduction_vs_CoopK2_pct": round((1.0 - coop_k2_text_org5 / coop_k2_text_base) * 100.0, 2),
            "text_4blk_CoopK4_base_ms": round(coop_k4_text_base, 2),
            "text_4blk_CoopK4_org5_ms": round(coop_k4_text_org5, 2),
            "text_4blk_CoopK4_reduction_vs_CoopK4_pct": round((1.0 - coop_k4_text_org5 / coop_k4_text_base) * 100.0, 2),
            "text_4blk_CoopK4_reduction_vs_1TSeg_pct": round((1.0 - coop_k4_text_org5 / 28.77) * 100.0, 2),
        },
        "gate_verdict": "PASS_TO_PROTOTYPE",
        "reason": (
            f"Clears >=15% gate on text K=4 (-{(1.0 - coop_k4_text_org5 / coop_k4_text_base) * 100.0:.1f}% vs Coop K=4, "
            f"-{(1.0 - coop_k4_text_org5 / 28.77) * 100.0:.1f}% vs 1T Segmented) and even larger on RLE1-heavy runs blocks, "
            "while contrasting cleanly with Open-route Org2/Org3A/Org3B."
        ),
    })

    # ------------------------------------------------------------------
    # Org 6: Fine-Grained Tile Pipeline (N=450 anchors, ~2 KiB tiles)
    # ------------------------------------------------------------------
    orgs.append({
        "id": "Org6_FineGrained_N450_Pipeline",
        "name": "Fine-grained N=450 (~2 KiB) anchor tiling to push Wikidata p_QF from 69% to 90%",
        "regime": "Single-block Open latency",
        "target_critical_path": "Same as Org3A (482 us), attempting higher p_QF",
        "hybrid_qf4_role": "Raises p_QF from 69% -> 90%, saving ~0.5 KiB metadata vs N=96",
        "charges": {
            "extra_anchor_checks_and_fragmentation_us": "+15..25 us (4.7x more segment boundaries, shorter chase bursts, 4.7x more crc_combine & seam checks)",
            "load_balance_gain_vs_N96": "< 2% (N=96 already gives 12-24 segments/core at K=4..8)",
        },
        "e2e_upper_bound": {
            "strictly_dominated_by": "Org3A_OpenPar_FusedSpec_Contig (N=96)",
            "net_delta_vs_Org3A_us": "+15..+25 us slower",
        },
        "gate_verdict": "REJECTED_PRE_IMPL",
        "reason": "Strictly dominated by N=96 (Org3A/Org3B): 4.7x more segment boundaries & CRC combines for <2% load-balance gain and ~0.5 KiB storage delta.",
    })

    return orgs


def main() -> None:
    anchors = load_v0540_anchors()
    clustering = measure_local_corpora_clustering()
    orgs = evaluate_organizations(anchors)

    report = {
        "schema": 1,
        "iteration": 6,
        "baseline_version": "0.5.40",
        "frozen_gate": {
            "min_e2e_wall_reduction_pct": MIN_E2E_WALL_REDUCTION_PCT,
            "scope": "Prototype and independently VM-screen only organizations clearing >= 15% E2E wall reduction on a real critical path against the strongest 0.5.40 baseline; preserve all rejected designs.",
        },
        "v0540_anchors": anchors,
        "local_corpora_rle1_clustering": clustering,
        "organizations": orgs,
    }

    out_dir = Path(__file__).resolve().parent / "results" / "iter6_bounds"
    out_dir.mkdir(parents=True, exist_ok=True)
    out_path = out_dir / "bounds_report.json"
    out_path.write_text(json.dumps(report, indent=2) + "\n")

    print("=== ITERATION 6: 0.5.40 INTRA-BLOCK PARALLEL UPPER BOUNDS (PRE-IMPLEMENTATION GATE) ===")
    print(f"0.5.40 Open block (Wikidata mean): {anchors['total_blk_us_ex_magic_0540_est']:.1f} us/blk "
          f"(serial floor ~608.1 us = 55.8%, parallelizable wiring+chase+spell_settle = 482.1 us = 44.2%)")
    print(f"Wikidata 233-block Jensen p_QF by N anchors: "
          + ", ".join(f"N={k}: {v['jensen_qf_frac']*100:.1f}%" for k, v in anchors["qf_by_anchors_233_wikidata"].items()))
    print("\n--- Candidate Organizations ---")
    for o in orgs:
        print(f"  [{o['gate_verdict']:17s}] {o['id']}: {o['reason']}")
    print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
