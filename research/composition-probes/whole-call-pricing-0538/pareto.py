#!/usr/bin/env python3
"""Overlap-aware composition pricing and quantitative Pareto frontier for v0.5.38.

Evaluates:
  - Competing proposed controls (A2, H81, b2v9, LB64, S, W1, FIUW8)
  - Multicore lifecycle candidates (Q3, prefault-128k, prefault-block, worker-free, hosted-links)
  - Research-campaign envelopes (compressed-fe A1, uc-intermediate lane pool, parallel Huffman)
  - Closed/held reference boundaries (2 MiB output pages [HELD], BSW non-fresh yardstick)

Strictly prevents double-counting via exclusive overlap groups and checks the
dual DRAM bandwidth roofline (33.9 GB/s peak, 85% sustained).
"""

from __future__ import annotations

import json
import random
from dataclasses import dataclass
from typing import Dict, List, Set, Tuple

from model import (
    DRAM_0535_BB,
    DRAM_PEAK_GBS,
    GAP_MS,
    TARGET_10GBS_MS,
    X4_API_0538_MS,
    X4_BYTES,
    dram_wall_floor_ms,
    predict_fault_contention_factor,
)


@dataclass(frozen=True)
class Candidate:
    cid: str
    label: str
    tier: str                 # "proposed", "conditional", "stop", "envelope", "yardstick_closed"
    overlap_groups: Tuple[str, ...]
    # Wall delta on fresh x4 10T (negative = FASTER, positive = SLOWER)
    # (lo_best, central, hi_worst) in ms
    dwall_ms: Tuple[float, float, float]
    # DRAM traffic delta in B/B (negative = less traffic)
    dbb: Tuple[float, float, float]
    unsafe_added: int
    distinct_note: str
    requires: str
    reopen_if: str
    source: str


def candidate_catalog() -> Dict[str, Candidate]:
    """Single source of truth for all competing controls and envelopes.

    Sign convention: NEGATIVE dwall_ms = faster than 125.77 ms baseline.
    """
    items = [
        # --- Currently proposed PRs (mutually exclusive groups enforced!) ---
        Candidate(
            cid="A2",
            label="A2: separate Program::tape + small-block s.ll copy (PR #4104/#4109)",
            tier="proposed",
            overlap_groups=("page_tape",),
            # Central 1.1 ms (0.9-1.3 ms memset removal); lo=-2.0 ms if i9 buffer bloat matters;
            # hi=-0.5 ms if store-buffer hides memset. Does NOT reduce cache-line fetches (replay-4).
            dwall_ms=(-2.0, -1.1, -0.5),
            dbb=(-0.08, -0.02, 0.02),
            unsafe_added=0,
            distinct_note="smaller gain (fewer small blocks n<=64 KiB)",
            requires="PR #4104 i9 run (also measures 0.5.38 IMC traffic)",
            reopen_if="PR #4104 measures ratio < 0.992 on x4 AND no guard regression",
            source="PR #4109; twm-LEDGER.md; fresh-output replay-4-a2.txt",
        ),
        Candidate(
            cid="H81",
            label="H81: 1-pass strip constructor + RLE1 candidates (PR #4105/#4111)",
            tier="proposed",
            overlap_groups=("strip_ctor", "aa_wire_rle1"),
            # Callgrind U 0.9647 (dIr -62.3M, dBcm -997k, dDL -255k); 0.65-0.85x realisation vs PR #4111 0.60x
            dwall_ms=(-3.6, -2.8, -2.0),
            dbb=(-0.10, -0.04, 0.00),
            unsafe_added=0,
            distinct_note="h06 U=0.976 (~-1.6 to -2.2 ms equiv)",
            requires="PR #4111 i9 comparison vs stock and b2v9",
            reopen_if="beats both stock and b2v9 on D+J layouts with no c06 regression",
            source="PR #4111 counts-pr4111.tsv",
        ),
        Candidate(
            cid="b2v9",
            label="b2v9: 3-pass strip constructor + RLE1 candidates (PR #4106/#4111)",
            tier="proposed",
            overlap_groups=("strip_ctor", "aa_wire_rle1"),
            # Callgrind U 0.9622 (dIr -48.6M, dBcm -1.46M, dDL -166k); trades +13.7M Ir for -458k Bcm vs H81
            dwall_ms=(-3.7, -3.0, -2.2),
            dbb=(-0.08, -0.03, 0.00),
            unsafe_added=0,
            distinct_note="h06 U=0.975 (~-1.7 to -2.3 ms equiv)",
            requires="PR #4111 i9 comparison vs stock and H81",
            reopen_if="beats both stock and H81 on D+J layouts with no c06 regression",
            source="PR #4111 counts-pr4111.tsv",
        ),
        Candidate(
            cid="LB64",
            label="LB64: width-class spelling + long-word CRC seeds on b2v9 (PR #4111)",
            tier="proposed",
            overlap_groups=("word_crc_width",),
            # Callgrind U 0.9834/0.9862 (dIr -70.9M, dBcm +162k, dDL +415.5k = +106 MB/x4!)
            # Priced with explicit 10W L3-cliff DL risk (17-32 cyc/miss) -> -0.3 to -1.1 ms
            dwall_ms=(-1.2, -0.7, +0.2),
            dbb=(+0.02, +0.09, +0.18),
            unsafe_added=2,
            distinct_note="RISK: h06 U=1.0008/1.0015 (only 4/136 blocks accept it); loss stops LB64",
            requires="PR #4111 i9 run + Rust 1.80 restatement + B5 unsafe review of 2 calls",
            reopen_if="measured lb64/b2v9 < 1.000 on x4 D+J AND no h06 regression",
            source="PR #4111 counts-pr4111.tsv; contradiction C5",
        ),
        Candidate(
            cid="S",
            label="S: sparse rank handoff for RLE1 + plain vector wire (PR #4100)",
            tier="proposed",
            overlap_groups=("aa_wire_rle1",),
            # PR #4100 forecast: 124.66 ms (-1.11 ms); mutually exclusive with H81/b2v9/W1
            dwall_ms=(-1.6, -1.1, -0.5),
            dbb=(-0.03, -0.01, 0.01),
            unsafe_added=0,
            distinct_note="retains original wiring savings; excludes H81/b2v9",
            requires="PR #4100 i9 comparison (only if H81/b2v9 lose)",
            reopen_if="H81 and b2v9 both lose on i9",
            source="PR #4100 (dropped in PR #4105)",
        ),
        Candidate(
            cid="W1",
            label="W1: ordered J3 queries + plain vector wire (PR #4097)",
            tier="proposed",
            overlap_groups=("aa_wire_rle1",),
            # PR #4097 forecast: -0.564 ms; DL misses rose in simulation
            dwall_ms=(-1.0, -0.56, +0.1),
            dbb=(0.00, +0.02, +0.05),
            unsafe_added=0,
            distinct_note="LL data misses rose on held worker sim",
            requires="PR #4097 i9 comparison (dominated by b2v9/H81 on counts)",
            reopen_if="b2v9, H81, and S all fail on i9",
            source="PR #4097",
        ),
        Candidate(
            cid="FIUW8",
            label="FIUW8: width-coded spelling + word CRCs >=128B (PR #4101)",
            tier="proposed",
            overlap_groups=("word_crc_width",),
            # PR #4101 forecast: -0.19 to -0.43 ms (0.996/0.998); overlaps LB64!
            dwall_ms=(-0.50, -0.31, -0.05),
            dbb=(-0.06, -0.03, 0.00),
            unsafe_added=0,
            distinct_note="pays for unused seeds on non-Wikidata stress (-1.37 ms est.)",
            requires="PR #4101 i9 comparison (sub-bar; overlaps LB64)",
            reopen_if="LB64 fails h06 guard AND FIUW8 clears both layouts + stress",
            source="PR #4101",
        ),

        # --- Multicore lifecycle candidates (conditional or STOP!) ---
        Candidate(
            cid="hosted_links",
            label="Links leased on block's own predicted output (fresh-output cache-1)",
            tier="conditional",
            overlap_groups=("output_hosting",),
            # fresh-output replay-1/pool-1: 3,931 DRAM lines saved minus 5,084 L3 output hits -> 0.7-1.8 ms net
            # before guess/lease overhead -> [-2.3, -1.0, +0.5]
            dwall_ms=(-2.3, -1.0, +0.5),
            dbb=(-0.38, -0.25, -0.10),
            unsafe_added=1,
            distinct_note="loss at 4 workers; chase reads links unchecked (B5 OOB risk)",
            requires="PR #4104 IMC traffic confirming PREDICTIONS.md R1-R5 + B5 lease proof",
            reopen_if="0.5.38 IMC confirms >= +0.25 GB read cliff from 8->10 workers",
            source="fresh-output-pay-once/ideas/FRONTIER.md; replay/README.md",
        ),
        Candidate(
            cid="worker_free",
            label="Scratch freed by idle workers (pages-1; built twice, VM STOPs)",
            tier="conditional",
            overlap_groups=("scratch_free",),
            # serial_gap.py: 2.04-2.40 ms on i9; stopped twice on VM (#3912, local-finish-schedule)
            dwall_ms=(-2.1, -0.8, +0.3),
            dbb=(0.00, 0.00, 0.00),
            unsafe_added=0,
            distinct_note="distinct serial free is 4.11 ms (bigger upside if absorbable)",
            requires="real i9 pool replay showing idle worker headroom + new premise",
            reopen_if="i9 pool trace proves tail workers absorb 14k munmap faults without contention",
            source="fresh-output-pay-once/LEDGER.md s2; FRONTIER.md",
        ),
        Candidate(
            cid="Q3",
            label="STOP Arm Q3: early length publish, own worker spells (i9 measured)",
            tier="stop",
            overlap_groups=("page_tape",),
            dwall_ms=(+0.63, +0.63, +0.63),
            dbb=(0.00, 0.00, 0.00),
            unsafe_added=0,
            distinct_note="x1 measured 1.0126 [1.0054, 1.0198] SLOWER",
            requires="none (closed)",
            reopen_if="i9 trace shows many waiting programs (pool.c says 10.5 avg live)",
            source="2026-12-17-bwt-interval-rle1-tilecrc-spell-readback.md",
        ),
        Candidate(
            cid="prefault_128k",
            label="STOP direct-prefault-128k: MADV_POPULATE_WRITE 128 KiB (i9 measured)",
            tier="stop",
            overlap_groups=("fault_batching",),
            dwall_ms=(-1.2, +0.4, +1.7),
            dbb=(0.00, +0.05, +0.10),
            unsafe_added=1,
            distinct_note="distinct-1200: 1.0103 [1.0012, 1.0194] SLOWER (+3.3 ms)",
            requires="none (closed)",
            reopen_if="different kernel fault entry cost or offcore RFO behavior",
            source="2026-12-22-direct-prefault-128k-readback.md",
        ),
        Candidate(
            cid="prefault_block",
            label="STOP direct-prefault-block: MADV_POPULATE_WRITE per block (i9 measured)",
            tier="stop",
            overlap_groups=("fault_batching",),
            dwall_ms=(+0.2, +3.4, +6.7),
            dbb=(0.00, +0.08, +0.15),
            unsafe_added=1,
            distinct_note="distinct-1200: 1.0312 [1.0201, 1.0425] SLOWER",
            requires="none (closed)",
            reopen_if="none on 4 KiB pages",
            source="2026-12-22-direct-prefault-128k-readback.md",
        ),

        # --- Active research-campaign envelopes (UNBUILT, distinct mechanisms) ---
        Candidate(
            cid="env_cfe_A1",
            label="ENVELOPE compressed-fe A1: late-labels front end (e1a43808, unbuilt)",
            tier="envelope",
            overlap_groups=("front_end",),
            # Draft forecast: -55 to -75 core-ms (-5 to -7 ms wall); not yet built/red-teamed
            dwall_ms=(-7.5, -5.8, -3.5),
            dbb=(-0.20, -0.10, 0.00),
            unsafe_added=1,
            distinct_note="serves only Open blocks; non-Open needs run-records form",
            requires="compressed-fe wave 1 red-team, build in kern/, i9 verification",
            reopen_if="prototype verifies <=24 slots/lit and exactness across corpora",
            source="compressed-front-end/prices/A1-late-labels.draft.md (e1a43808)",
        ),
        Candidate(
            cid="env_uc_50",
            label="ENVELOPE uc-intermediate: 50% of lane pool removed (unbuilt research)",
            tier="envelope",
            overlap_groups=("strip_ctor", "aa_wire_rle1", "uc_lane_pool"),
            # Lane pool = 131-144 ms x1 = 524-576 core-ms x4 (~53-58 ms wall).
            # 50% = -26 to -29 ms wall (note: supersedes b2v9/H81/S/W1!).
            dwall_ms=(-29.0, -24.0, -17.0),
            dbb=(-1.10, -0.75, -0.40),
            unsafe_added=2,
            distinct_note="must also transfer to m/n=0.225 distinct blocks (n/m=4.46)",
            requires="new exact intermediate representation beating constructor-first pricing",
            reopen_if="body clears >=9.8 ms x1 checked bar AND cuts working set under 2 MiB L3 share",
            source="uc-intermediate/model/MODEL.md (b95d013c)",
        ),
        Candidate(
            cid="env_huff_50",
            label="ENVELOPE Huffman: 50% scan cut (requires multi-stream/new kernel, unbuilt)",
            tier="envelope",
            overlap_groups=("huffman",),
            # huffman_scan = 142.6 core-ms (14.3 ms wall); single-loop serial chain = 7 cyc/lookup
            dwall_ms=(-8.5, -7.1, -5.0),
            dbb=(-0.05, 0.00, 0.00),
            unsafe_added=1,
            distinct_note="rolling two-lane interleave (0.89-0.92x Haswell VM) still unclosed",
            requires="escape 7-cycle dependent bit-offset chain without L1d spill",
            reopen_if="register-clean 2-block interleave in pool beats shipped on i9",
            source="compressed-front-end/CLOSED.md; i9-stage-counters.json",
        ),
        Candidate(
            cid="env_crc_drop",
            label="ENVELOPE CRC/RLE1 cut: 50% of post-spell output scan (unbuilt)",
            tier="envelope",
            overlap_groups=("word_crc_width",),
            # rle1 + crc = 65.5 core-ms (6.6 ms wall); 50% = -3.3 ms wall (overlaps LB64/FIUW8!)
            dwall_ms=(-3.8, -3.0, -1.8),
            dbb=(-0.45, -0.30, -0.15),
            unsafe_added=0,
            distinct_note="requires fused tile CRC inside spell_inline_long without extra flush",
            requires="fused L1-tile CRC+RLE1 on direct output (avoiding 99 ms tile-flush STOP)",
            reopen_if="word-level CRC seeds carry <0.1 ms setup on short-word blocks",
            source="fresh-output-pay-once/BOUNDS.md; dead-ends.tsv:184",
        ),

        # --- Closed / Held reference boundaries (NOT proposed, NOT reopened!) ---
        Candidate(
            cid="BOUND_2M_HELD",
            label="HELD BOUNDARY: 2 MiB output pages (CLOSED by owner policy; NOT proposed)",
            tier="yardstick_closed",
            overlap_groups=("held_huge_pages",),
            # Corrected replay-5-places: +7 to +14 ms before waits/admission/fragmentation
            dwall_ms=(-14.0, -10.5, -7.0),
            dbb=(-0.10, +0.20, +0.50),
            unsafe_added=0,
            distinct_note="HELD: mTHP never under 4 KiB contract; clearing rate unmeasured",
            requires="OWNER ONLY (3 reopening conditions; DO NOT reopen here)",
            reopen_if="owner explicitly satisfies the 3 huge-page reopening conditions",
            source="fresh-output-pay-once/BOUNDS.md (replay-5-places corrected)",
        ),
        Candidate(
            cid="YARD_BSW_NONFRESH",
            label="NON-FRESH YARDSTICK: recycled output+scratch+threads (violates objective)",
            tier="yardstick_closed",
            overlap_groups=("nonfresh",),
            # 0.5.35 BSW saved 21.6 ms; 0.5.38 in-memory reader = 108.1 ms (-17.7 ms)
            dwall_ms=(-21.6, -18.5, -16.5),
            dbb=(-1.10, -0.80, -0.50),
            unsafe_added=0,
            distinct_note="violates fresh contiguous Vec<u8> objective",
            requires="OWNER API CHANGE (decode_parallel_into / reused buffer)",
            reopen_if="owner changes release objective from fresh allocation to caller buffer",
            source="output-reuse BSW; 0.5.38 in-memory reader 7.76 GB/s",
        ),
    ]
    return {c.cid: c for c in items}


def triangular(rng: random.Random, lo: float, mid: float, hi: float) -> float:
    if lo == hi:
        return mid
    return rng.triangular(lo, hi, mid)


def evaluate_portfolio(
    name: str,
    cids: List[str],
    cat: Dict[str, Candidate],
    draws: int = 5000,
    seed: int = 20261226,
    allow_held: bool = False,
) -> Dict:
    """Price one exact composition with overlap checks, DRAM cap, and Monte Carlo."""
    seen_groups: Dict[str, str] = {}
    selected: List[Candidate] = []
    for cid in cids:
        c = cat[cid]
        if c.tier == "yardstick_closed" and not allow_held:
            raise ValueError(f"Refusing to include closed/held boundary {cid} in active portfolio {name}")
        for g in c.overlap_groups:
            if g in seen_groups:
                raise ValueError(f"DOUBLE-COUNT BLOCKED in {name}: {cid} overlaps {seen_groups[g]} on group '{g}'")
            seen_groups[g] = cid
        selected.append(c)

    # Apply historical multi-body stack attenuation (c ~ Uniform(0.84, 0.96)) ONLY when
    # >= 2 unmeasured research envelopes/proposed bodies compose together on CPU.
    unmeasured_positive = [c for c in selected if c.tier in ("proposed", "conditional", "envelope") and c.dwall_ms[1] < 0]
    use_stack_c = len(unmeasured_positive) >= 2

    rng = random.Random(seed)
    walls_cpu = []
    walls_dram100 = []
    walls_dram85 = []
    bbs = []
    p_hit_target_100 = 0
    p_hit_target_85 = 0

    for _ in range(draws):
        dw_raw = sum(triangular(rng, *c.dwall_ms) for c in selected)
        dbb_raw = sum(triangular(rng, *c.dbb) for c in selected)
        # Scale minor concurrency variance around eta_par = 9.94 [9.90, 9.99]
        eta_mult = 9.94 / rng.uniform(9.90, 9.99)
        stack_c = rng.uniform(0.84, 0.96) if (use_stack_c and dw_raw < 0) else 1.0
        dw = dw_raw * eta_mult * stack_c
        w_cpu = X4_API_0538_MS + dw
        # Fault contention coupling penalty if we speed up on 4 KiB pages without huge pages
        has_2m = any(c.cid == "BOUND_2M_HELD" for c in selected)
        has_nonfresh = any(c.cid == "YARD_BSW_NONFRESH" for c in selected)
        if not (has_2m or has_nonfresh) and w_cpu < X4_API_0538_MS:
            p_lo, p_hi = predict_fault_contention_factor(w_cpu)
            w_cpu += rng.uniform(p_lo, p_hi)

        bb = max(1.407, DRAM_0535_BB + dbb_raw)  # floor = 1.407 B/B
        w_d100 = max(w_cpu, dram_wall_floor_ms(bb, 1.00))
        w_d85 = max(w_cpu, dram_wall_floor_ms(bb, 0.85))
        walls_cpu.append(w_cpu)
        walls_dram100.append(w_d100)
        walls_dram85.append(w_d85)
        bbs.append(bb)
        if w_d100 <= TARGET_10GBS_MS:
            p_hit_target_100 += 1
        if w_d85 <= TARGET_10GBS_MS:
            p_hit_target_85 += 1

    walls_cpu.sort()
    walls_dram100.sort()
    walls_dram85.sort()
    bbs.sort()
    q = lambda arr, p: round(arr[int(p * (len(arr) - 1))], 2)

    p50 = q(walls_dram100, 0.50)
    return {
        "name": name,
        "members": cids,
        "tiers": sorted({c.tier for c in selected}),
        "unsafe_added": sum(c.unsafe_added for c in selected),
        "stack_attenuation_applied": use_stack_c,
        "wall_cpu_only_ms": {"p10": q(walls_cpu, 0.10), "p50": q(walls_cpu, 0.50), "p90": q(walls_cpu, 0.90)},
        "wall_with_dram100_ms": {"p10": q(walls_dram100, 0.10), "p50": p50, "p90": q(walls_dram100, 0.90)},
        "wall_with_dram85_ms": {"p10": q(walls_dram85, 0.10), "p50": q(walls_dram85, 0.50), "p90": q(walls_dram85, 0.90)},
        "dram_bb_p50": round(bbs[len(bbs) // 2], 3),
        "gbs_p50": round(X4_BYTES / (p50 / 1000.0) / 1e9, 2),
        "delta_vs_0538_ms": round(p50 - X4_API_0538_MS, 2),
        "gap_closed_pct": round(100.0 * (X4_API_0538_MS - p50) / GAP_MS, 1),
        "remaining_gap_ms": round(p50 - TARGET_10GBS_MS, 2),
        "p_reach_10gbs_dram100": round(p_hit_target_100 / draws, 3),
        "p_reach_10gbs_dram85": round(p_hit_target_85 / draws, 3),
    }


def build_pareto_report() -> Dict:
    cat = candidate_catalog()

    # Verify naive additive double-counting is explicitly rejected by evaluate_portfolio
    double_count_blocked = False
    try:
        evaluate_portfolio("BAD_overlap", ["H81", "b2v9"], cat)
    except ValueError:
        double_count_blocked = True
    assert double_count_blocked

    double_count_lb64_fiuw8 = False
    try:
        evaluate_portfolio("BAD_lb64_fiuw8", ["LB64", "FIUW8"], cat)
    except ValueError:
        double_count_lb64_fiuw8 = True
    assert double_count_lb64_fiuw8

    # 1. Single competing controls
    singles = [
        evaluate_portfolio(f"single:{cid}", [cid], cat, allow_held=(cat[cid].tier == "yardstick_closed"))
        for cid in cat
    ]

    # 2. Valid non-overlapping compositions (currently proposed + conditional + research envelopes)
    portfolios = [
        ("baseline_0538", [], False),
        ("proposed_safe: b2v9 + A2", ["b2v9", "A2"], False),
        ("proposed_safe: H81 + A2", ["H81", "A2"], False),
        ("proposed_alt: S + A2 + FIUW8", ["S", "A2", "FIUW8"], False),
        ("proposed_full: b2v9 + LB64 + A2", ["b2v9", "LB64", "A2"], False),
        ("proposed_plus_cache: b2v9 + LB64 + A2 + hosted_links", ["b2v9", "LB64", "A2", "hosted_links"], False),
        ("proposed_plus_lifecycle: b2v9 + LB64 + A2 + hosted_links + worker_free", ["b2v9", "LB64", "A2", "hosted_links", "worker_free"], False),
        ("env_fe_plus_proposed: b2v9 + LB64 + A2 + hosted_links + cfe_A1", ["b2v9", "LB64", "A2", "hosted_links", "env_cfe_A1"], False),
        ("env_uc50_plus_fe: uc50 + A2 + cfe_A1 + hosted_links", ["env_uc_50", "A2", "env_cfe_A1", "hosted_links"], False),
        ("env_uc50_fe_huff50_crc50: uc50 + A2 + cfe_A1 + huff50 + crc50 + hosted_links + worker_free",
         ["env_uc_50", "A2", "env_cfe_A1", "env_huff_50", "env_crc_drop", "hosted_links", "worker_free"], False),
        # Held/non-fresh reference boundaries (strictly flagged!)
        ("REF_HELD_2M_only: BOUND_2M_HELD (DO NOT REOPEN)", ["BOUND_2M_HELD"], True),
        ("REF_HELD_2M_plus_proposed: BOUND_2M_HELD + b2v9 + LB64 + A2", ["BOUND_2M_HELD", "b2v9", "LB64", "A2"], True),
        ("REF_NONFRESH_BSW: recycled output+scratch (violates objective)", ["YARD_BSW_NONFRESH"], True),
    ]
    evals = [evaluate_portfolio(n, ms, cat, allow_held=ah) for n, ms, ah in portfolios]

    # Compute Pareto frontier among eligible fresh-4KiB portfolios on (wall_p50, unsafe_added)
    eligible = [e for e in evals if not e["name"].startswith("REF_")]
    frontier = []
    for a in eligible:
        dominated = any(
            (b["wall_with_dram100_ms"]["p50"] <= a["wall_with_dram100_ms"]["p50"]
             and b["unsafe_added"] <= a["unsafe_added"]
             and (b["wall_with_dram100_ms"]["p50"] < a["wall_with_dram100_ms"]["p50"]
                  or b["unsafe_added"] < a["unsafe_added"]))
            for b in eligible if b is not a
        )
        if not dominated:
            frontier.append(a["name"])

    # Exact gap arithmetic: where the remaining gap MUST come from on fresh 4 KiB
    gap_budget = {
        "v0538_fresh_ms": X4_API_0538_MS,
        "target_10gbs_ms": TARGET_10GBS_MS,
        "total_gap_ms": round(GAP_MS, 2),
        "best_proposed_only_p50_ms": next(e["wall_with_dram100_ms"]["p50"] for e in evals if e["name"].startswith("proposed_full")),
        "remaining_after_proposed_ms": round(next(e["wall_with_dram100_ms"]["p50"] for e in evals if e["name"].startswith("proposed_full")) - TARGET_10GBS_MS, 2),
        "must_come_from_fresh_4k": [
            "1. Massive cut in uc-intermediate lane pool (arena+elim+seal+wire+chase+spell_loop = 524-576 core-ms; need 50-70% = -26 to -40 ms wall) AND DRAM traffic cut >= 0.73 B/B (to <=3.39 B/B peak, <=2.88 B/B at 85%).",
            "2. Compressed-data front-end beyond #3940 (mtf+pass1 = 163 core-ms; A1 targets -5 to -7 ms wall).",
            "3. Escaping the 7-cycle serial Huffman dependency chain (huffman = 143 core-ms; 50% cut = -7 ms wall).",
            "4. Removing separate CRC/RLE1 read-back via fused direct-tile folding (65.5 core-ms; -3 to -4 ms wall).",
            "5. NOTE: even removing 100% of A2 + b2v9 + LB64 + hosted_links + worker_free only reaches ~118-121 ms (~7.0 GB/s), leaving ~35 ms (84% of the gap).",
            "6. NOTE: 2 MiB output pages remain HELD/CLOSED by owner policy (corrected paper bound +7 to +14 ms before waits/admission; still leaves ~28-35 ms even if owner ever reopened them).",
        ],
    }

    return {
        "double_count_guards_passed": double_count_blocked and double_count_lb64_fiuw8,
        "singles": singles,
        "portfolios": evals,
        "pareto_frontier_fresh_4k": frontier,
        "gap_budget": gap_budget,
        "candidates": [
            {
                "cid": c.cid,
                "label": c.label,
                "tier": c.tier,
                "overlap_groups": list(c.overlap_groups),
                "dwall_ms": list(c.dwall_ms),
                "dbb": list(c.dbb),
                "unsafe_added": c.unsafe_added,
                "distinct_note": c.distinct_note,
                "requires": c.requires,
                "reopen_if": c.reopen_if,
                "source": c.source,
            }
            for c in cat.values()
        ],
    }


if __name__ == "__main__":
    rep = build_pareto_report()
    print("=== PARETO FRONTIER (fresh 4 KiB eligible) ===")
    for e in rep["portfolios"]:
        mark = "*" if e["name"] in rep["pareto_frontier_fresh_4k"] else " "
        print(
            f" {mark} {e['name']:72s} | p50={e['wall_with_dram100_ms']['p50']:6.2f} "
            f"[{e['wall_with_dram100_ms']['p10']:6.2f},{e['wall_with_dram100_ms']['p90']:6.2f}] ms "
            f"| d85={e['wall_with_dram85_ms']['p50']:6.2f} | {e['gbs_p50']:4.2f} GB/s "
            f"| BB={e['dram_bb_p50']:4.2f} | unsafe={e['unsafe_added']} | gap={e['gap_closed_pct']:5.1f}%"
        )
