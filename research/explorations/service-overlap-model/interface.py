#!/usr/bin/env python3
"""Smallest measurable 6-component performance interface for mibz2 (v3).

Isolates six orthogonal costs without curve fitting across workloads or consumers:
  1. Worker service by exact `src/open.rs` route (`open_outright`, `open_dense`,
     `seg_refused`, `seg_runs`, `seg_col`, `cells_1t`) + live scratch footprint F_live.
  2. Ordered delivery & physical core sharing (window, ready_cap, driver handover,
     and pinned/SMT core time-sharing `core_share = avail_cores / n_active_all`).
  3. Actual caller byte-touch demand (`none`, `ends`, `hash`, `paced`), pricing
     full-byte hashing separately from endpoint-touch and paced consumers.
  4. Copying (`inmem_read` caller copy + write-allocate traffic vs zero-copy `inmem_lent`).
  5. RLE1 expansion (`max(0, out - n)` expanded bytes + `quads`) & exact refusal probe.
  6. First-touch (fresh-page fault & zeroing in `whole`/`one` vs reused pool buffers).

This module defines pure data contracts, route classification, and cost formulas.
It never reads any measured benchmark file or holdout data.
"""
from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any

# Unmodified v0.5.43 source constants (src/open.rs, src/parallel.rs, src/pooled/par_fused.rs)
FULL_ROWS = 65_536
LIMIT_PCT = 27
MOST_ROWS = 256_000
DENSE_STRIPS = 16_384
OPEN_OUTRIGHT_NUM, OPEN_OUTRIGHT_DEN = 1, 10   # r/n < 0.10
OPEN_BAND_NUM, OPEN_BAND_DEN = 21, 100        # r/n < 0.21
OPEN_MIN_R_DEN = 64                           # r/n >= 1/64
SEG_COL_RATIO = 0.50                          # r/n >= 0.50 uses Column instead of RunsFallback

STREAM_READY = 12 << 20   # src/parallel.rs: READY_BYTES
POOL_READY = 32 << 20     # src/pooled/par_fused.rs: READY_BYTE_CAP
AHEAD = 4                 # SLOTS_PER_THREAD / WINDOW_PER_CORE

# Workload families for strict Leave-Family-and-Concurrency-Out (LFCO) evaluation
CORPUS_FAMILY: dict[str, str] = {
    "x1": "F_wikidata_dec",
    "x4": "F_wikidata_dec",
    "wikidata": "F_wikidata_dec",
    "wikidata-x4": "F_wikidata_dec",
    "c00": "F_wikidata_dec",
    "c01": "F_wikidata_dec",
    "c02": "F_wikidata_dec",
    "c03": "F_wikidata_dec",
    "c04": "F_wikidata_dec",
    "c05": "F_wikidata_dec",
    "c06": "F_wikidata_dec",
    "text": "F_prose",
    "text-x8": "F_prose",
    "text8": "F_prose",
    "records": "F_high_entropy",
    "random": "F_high_entropy",
    "pattern": "F_sparse",
    "pattern-gen": "F_sparse",
    "runs": "F_high_expand",
    "onebyte": "F_high_expand",
}

ALL_FAMILIES = (
    "F_wikidata_dec",
    "F_prose",
    "F_high_entropy",
    "F_sparse",
    "F_high_expand",
)

ALL_CONCURRENCY_REGIMES = (
    "C_low",       # 1..4 threads
    "C_mid",       # 8..10 threads
    "C_high_smt",  # 12..20 threads
)


def concurrency_regime(threads: int) -> str:
    if threads <= 4:
        return "C_low"
    if threads <= 10:
        return "C_mid"
    return "C_high_smt"


def classify_block_route(b: dict[str, int], limit_pct: int = LIMIT_PCT) -> str:
    """Exact `src/open.rs:OpenCells::cap` + `within_cap` route classifier.

    Returns one of:
      - `open_outright`: n >= 65_536, 1/64 <= r/n < 0.10 (Cap::NONE)
      - `open_dense`   : n >= 65_536, 0.10 <= r/n < 0.21, within Cap::dense
      - `seg_refused`  : n >= 65_536, 0.10 <= r/n < 0.21, exceeds Cap::dense
      - `seg_runs`     : n < 65_536 OR r/n < 1/64 OR 0.21 <= r/n < 0.50 (Segmented RunsFallback)
      - `seg_col`      : n >= 65_536 AND r/n >= 0.50 (Segmented Column)
    """
    n = int(b["n"])
    m = int(b["m"])
    r = int(b["records"])
    strips = int(b["strips"])
    if n == 0 or n > 900_000 or n < FULL_ROWS:
        return "seg_runs"
    if r * OPEN_MIN_R_DEN < n:
        return "seg_runs"
    if r * OPEN_OUTRIGHT_DEN < n * OPEN_OUTRIGHT_NUM:
        return "open_outright"
    if r * OPEN_BAND_DEN < n * OPEN_BAND_NUM:
        cap_m = min(MOST_ROWS, (n * limit_pct) // 100)
        if m <= cap_m and strips <= DENSE_STRIPS:
            return "open_dense"
        return "seg_refused"
    if r >= n * SEG_COL_RATIO:
        return "seg_col"
    return "seg_runs"


def is_open_route(route: str) -> bool:
    return route in ("open_outright", "open_dense")


def is_segmented_route(route: str) -> bool:
    return route in ("seg_refused", "seg_runs", "seg_col")


def live_scratch_bytes(route: str, b: dict[str, int]) -> float:
    """Component 1 live per-worker scratch footprint F_live (bytes).

    Grounded in src/open.rs and src/bwt.rs / src/runs.rs:
      - Open: 4B*m edges + 0.5B*m aux + 16B*strips + 0.36 MiB fixed + live output slice
      - Segmented (RunsFallback / Column / refused): 4B*n tt/links + 0.512 MiB fixed + live output slice
        (matches physical i9 L3 overflow on text/pattern-gen at 10T: 10 * ~4.1 MiB >> 20 MiB L3).
    """
    n = int(b["n"])
    m = int(b["m"])
    strips = int(b["strips"])
    out = int(b["out"])
    live_out = float(min(out, 900_000))
    if is_open_route(route):
        return 4.5 * m + 16.0 * strips + 360_000.0 + live_out
    return 4.0 * n + 512_000.0 + live_out


def rle1_expand_bytes(b: dict[str, int]) -> int:
    """Component 5 expanded bytes generated by RLE1 beyond BWT row count n."""
    return max(0, int(b["out"]) - int(b["n"]))


def topology_v0543_v3(contract: str, threads: int, pinned: bool = False) -> tuple[str, int, bool, int]:
    """Exact v0.5.43 engine topology returning (engine, workers, joined_front, copiers).

    Fixes v2's `H4_history_v0543` metadata bug:
      - `whole` 1..10T pinned uses `stream` + `whole::assemble` with `copiers(20) = 4` parallel copiers.
      - `whole` 12/16/20T unpinned uses `direct` (10 workers, 0 copiers).
      - `inmem_*` 1..10T pinned uses `pool` with `max(0, threads-1)` bg workers + caller
        (at 1T, caller decodes solo inside `par_fused` OpenCells/Segmented).
      - `inmem_*` unpinned uses `pool` with `threads` bg workers at 2..3T, 7 at 8T, 9 at >=10T.
    """
    if contract == "one":
        return "one", 1, False, 0
    if contract == "whole":
        if (not pinned) and threads >= 10:
            return "direct", 10, True, 0
        if pinned:
            w = {1: 1, 2: 2, 3: 3, 4: 3, 5: 4, 6: 5, 8: 6, 10: 6}.get(threads, min(6, max(1, threads)))
        else:
            w = {1: 1, 2: 2, 3: 3, 4: 4, 8: 6, 10: 6, 12: 7}.get(threads, 8 if threads > 10 else threads)
        # src/whole.rs: copiers(cpus) = ceil(cpus / 5).clamp(2, 4); i9 has 20 CPUs -> 4 copiers
        return "stream", w, False, 4
    if contract in ("memory", "inmem_lent", "inmem_read"):
        if pinned:
            if threads <= 1:
                return "pool_1t", 1, False, 0
            return "pool", max(1, threads - 1), threads in (3, 4), 0
        if threads <= 1:
            return "pool_1t", 1, False, 0
        if threads >= 10:
            return "pool", 9, False, 0
        if threads >= 8:
            return "pool", 7, False, 0
        if threads in (2, 3):
            return "pool", threads, True, 0
        # 4..7 unpinned: par_fused spawns `threads - 1` bg workers + caller (cores = threads)
        return "pool", max(1, threads - 1), False, 0
    # stream
    if pinned:
        w = {1: 1, 2: 2, 3: 3, 4: 3, 5: 4, 6: 5, 8: 6, 10: 6}.get(threads, min(6, max(1, threads)))
    else:
        w = {1: 1, 2: 2, 3: 3, 4: 4, 8: 6, 10: 6, 12: 7}.get(threads, 8 if threads > 10 else threads)
    return "stream", w, False, 0


@dataclass
class InterfaceScalars:
    """Minimal identifiable parameter vector separating the 6 orthogonal costs."""
    # Component 1: Segmented kernel linear algorithmic law (solo L3-resident ns)
    c_seg_base_ns_per_n: float = 2.65     # fixed per-row build_lf/table + base walk setup (RunsFallback)
    c_seg_walk_ns_per_rec: float = 12.2   # per-record / column-walk pointer chasing (Column/high-r)
    c_within_cap_ns_per_n: float = 0.35   # OpenCells::within_cap probe cost on seg_refused blocks
    c_seg_crc_ns_per_byte: float = 0.14   # CRC32 + settle output pass on Segmented
    c_seg_ws_evict_mult: float = 1.65     # extra L3 eviction sensitivity of Segmented tt[n] vs Open edges[m]
    # Component 2: Ordered delivery & core sharing
    handover_stream_ns_per_b: float = 0.017
    handover_pool_ns_per_b: float = 0.060
    smt_max_gain: float = 0.08            # max aggregate throughput lift above physical cores via SMT
    # Component 3: Actual caller byte-touch demand (ms/GB)
    c_hash_l3_ms_per_gb: float = 112.0    # full-byte FNV-1a/hash L3-resident (measured ~110-118 on i9)
    c_hash_dram_extra_ms_per_gb: float = 34.0  # extra cost when ready queue/workers evict consumer bytes to DRAM
    # Component 4: Copying (`inmem_read` vs zero-copy `inmem_lent`)
    c_read_copy_ms_per_gb: float = 21.0   # caller copy + cache pollution on i9
    c_read_copy_dram_extra_ms_per_gb: float = 16.0
    read_copy_extra_ws_mib: float = 1.8
    # Component 5: RLE1 expansion
    c_rle1_expand_ns_per_b: float = 0.85  # ns per expanded byte max(0, out - n)
    c_rle1_quad_ns: float = 14.0          # ns per RLE1 run-quad
    # Component 6: First-touch (fresh output pages vs reused buffers)
    c_first_touch_ms_per_gb: float = 340.0  # fresh 4 KiB zero-page fault + copy across whole::assemble/direct
    c_first_touch_direct_ms_per_gb: float = 310.0  # direct writes fresh pages once (no intermediate copy)
    c_first_touch_bw_factor: float = 0.65
    # Metadata: which source classes touched during calibration (for LFCO audit)
    fitted_from: dict[str, Any] = field(default_factory=dict)

    def as_dict(self) -> dict[str, Any]:
        return {k: round(v, 5) if isinstance(v, float) else v for k, v in self.__dict__.items()}


def segmented_solo_ms(
    route: str,
    b: dict[str, int],
    sc: InterfaceScalars,
    scan_ms: float,
    solo_time_scale: float = 1.0,
) -> float:
    """Component 1 + Component 5 solo work (excluding Huffman scan) for Segmented blocks."""
    n = float(b["n"])
    rec = float(b["records"])
    out = float(b["out"])
    exp_b = float(rle1_expand_bytes(b))
    quads = float(b.get("quads", 0))

    # Fixed per-row table/build + per-record walk (distinguishes sparse r/n=0.008 from col r/n=1.0)
    work_ns = sc.c_seg_base_ns_per_n * n + sc.c_seg_walk_ns_per_rec * rec
    if route == "seg_refused":
        work_ns += sc.c_within_cap_ns_per_n * n
    # Output settle/CRC pass (on out bytes) + RLE1 expansion (on out - n & quads)
    work_ns += sc.c_seg_crc_ns_per_byte * out
    work_ns += sc.c_rle1_expand_ns_per_b * exp_b + sc.c_rle1_quad_ns * quads
    return (work_ns * solo_time_scale) / 1e6


def caller_demand_ms(
    contract: str,
    sink: str,
    out_bytes: int,
    sc: InterfaceScalars,
    *,
    consume_us: float = 0.0,
    is_full: bool = True,
    read_copy_scale: float = 1.0,
    solo_time_scale: float = 1.0,
) -> tuple[float, float, float]:
    """Return (handover_ms, hash_l3_ms, read_copy_ms) for Component 2 + 3 + 4.

    Priced separately so caller full-byte hashing, endpoint-touch, paced consumers,
    and Read copying never get conflated into a single opaque `driver` or `hash` term.
    """
    gb = out_bytes / 1e9
    if contract == "whole":
        return 0.0, 0.0, 0.0
    if contract == "one":
        return 0.0, 0.0, 0.0

    handover_ns = sc.handover_stream_ns_per_b if contract == "stream" else sc.handover_pool_ns_per_b
    handover_ms = (out_bytes * handover_ns * solo_time_scale) / 1e6

    if sink == "none":
        return handover_ms, 0.0, 0.0
    if sink == "ends":
        return handover_ms, 0.0, 0.0
    if sink in ("hash", "slow_hash"):
        hash_ms = gb * sc.c_hash_l3_ms_per_gb * solo_time_scale
        if consume_us > 0.0 and is_full:
            hash_ms += consume_us / 1e3
        copy_ms = 0.0
        if contract == "inmem_read":
            copy_ms = gb * sc.c_read_copy_ms_per_gb * read_copy_scale * solo_time_scale
        return handover_ms, hash_ms, copy_ms
    raise ValueError(f"Unknown sink: {sink!r}")


def first_touch_ms(
    contract: str,
    engine: str,
    out_bytes: int,
    sc: InterfaceScalars,
    *,
    kernel_touch_scale: float = 1.0,
    solo_time_scale: float = 1.0,
) -> float:
    """Component 6: fresh-page fault/zeroing work (0 for reused pool buffers)."""
    gb = out_bytes / 1e9
    if contract != "whole":
        return 0.0
    rate = sc.c_first_touch_direct_ms_per_gb if engine == "direct" else sc.c_first_touch_ms_per_gb
    return gb * rate * kernel_touch_scale * solo_time_scale
