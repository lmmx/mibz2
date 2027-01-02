#!/usr/bin/env python3
"""v4 6-component measurable performance interface (fixing v3's 4 exact accounting bugs).

Prior versions preserved completely untouched:
  - v1 (`PARTIAL`): frozen_predictions.json / results/v1_*
  - v2 (`NOT_SUPPORTED`): frozen_predictions_v2.json / results/v2_*
  - v3 (`NOT_SUPPORTED`): frozen_predictions_v3.json / results/v3_*

Exact 4 corrections over v3:
  1. Separate `seg_runs` (`RunsFallback`, f(n, records)) vs `seg_col` (`Column`, f(n));
     never extrapolate `Column` linearly down to `RunsFallback`; explicit `fresh_process`
     per-worker cold scratch first-touch for `ab` full-process spans (`H3`).
  2. Eliminate double-counting `handover_pool + hash`: `hash` / `slow_hash` returns
     `(0.0, hash_ms, copy_ms)` so `c_hash_l3_ms_per_gb` is the total L3-resident caller
     byte-touch cost (including the delivery loop).
  3. Clean `c_read_copy_ms_per_gb` (clamped `[12, 28]` ms/GB, `out >= 20 MB` only).
  4. Realistic AVX2 `RLE1` expansion speed (`~0.40 ns/B` prior) and minimal 1-block edge.
"""
from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any

# Re-export unchanged source constants & exact `src/open.rs` route classifier from interface.py
import interface as I3

FULL_ROWS = I3.FULL_ROWS
LIMIT_PCT = I3.LIMIT_PCT
MOST_ROWS = I3.MOST_ROWS
STREAM_READY = I3.STREAM_READY
POOL_READY = I3.POOL_READY
AHEAD = I3.AHEAD
CORPUS_FAMILY = I3.CORPUS_FAMILY
ALL_FAMILIES = I3.ALL_FAMILIES
ALL_CONCURRENCY_REGIMES = I3.ALL_CONCURRENCY_REGIMES
concurrency_regime = I3.concurrency_regime
classify_block_route = I3.classify_block_route
is_open_route = I3.is_open_route
is_segmented_route = I3.is_segmented_route
live_scratch_bytes = I3.live_scratch_bytes
rle1_expand_bytes = I3.rle1_expand_bytes
topology_v0543_v3 = I3.topology_v0543_v3


@dataclass
class InterfaceScalarsV4:
    """Minimal identifiable parameter vector separating the 6 orthogonal costs (v4)."""
    # Component 1a: Segmented::RunsFallback (`seg_runs`, `seg_refused`: r/n < 0.50)
    c_runs_n_ns: float = 1.05             # fixed per-row table/build + base walk (pattern-gen ~1.05 ns/n)
    c_runs_rec_ns: float = 4.80           # per-record walk inside RunsFallback (text8 ~2.1 ns/n at r/n=0.222)
    c_within_cap_ns_per_n: float = 0.35   # OpenCells::within_cap probe cost on seg_refused blocks
    # Component 1b: Segmented::Column (`seg_col`: r/n >= 0.50, e.g. records/random)
    c_col_n_ns: float = 11.20             # per-row column walk (records/random ~11.2 ns/n solo)
    # Shared Segmented settle/CRC + L3 overflow sensitivity
    c_seg_crc_ns_per_byte: float = 0.14
    c_seg_evict_mult: float = 2.20        # applied to raw_evict_tax ONLY via evict_frac when WS > L3_eff
    # Cold per-worker scratch first-touch (fresh_process=True spans such as H3 `ab` child wall/cpu)
    c_scratch_ft_ms_per_gb: float = 520.0 # ~2.2 ms per 4 MiB Segmented worker, ~0.6 ms per Open worker
    c_input_read_ns_per_b: float = 0.12   # ~1.5 ms per 12 MB compressed input read
    # Component 2: Ordered delivery & core sharing
    handover_stream_ns_per_b: float = 0.017
    handover_pool_ns_per_b: float = 0.060
    smt_max_gain: float = 0.08
    spawn_ms_per_thread: float = 0.08
    edge_ms_per_gb: float = 0.60
    # Component 3: Actual caller byte-touch demand (TOTAL cost, NO double-counting with handover!)
    c_hash_l3_ms_per_gb: float = 96.0     # total L3-resident caller hash + delivery loop (~96 ms/GB)
    c_hash_dram_extra_ms_per_gb: float = 26.0
    # Component 4: Copying (`inmem_read` vs zero-copy `inmem_lent`)
    c_read_copy_ms_per_gb: float = 21.0   # caller copy cost (no clamp inflation)
    c_read_copy_dram_extra_ms_per_gb: float = 10.0
    read_copy_extra_ws_mib: float = 1.8
    # Component 5: RLE1 expansion (AVX2 realistic)
    c_rle1_expand_ns_per_b: float = 0.40
    c_rle1_quad_ns: float = 10.0
    # Component 6: First-touch (fresh output pages in `whole`, 0 for reused pool buffers)
    c_first_touch_ms_per_gb: float = 340.0
    c_first_touch_direct_ms_per_gb: float = 310.0
    c_first_touch_bw_factor: float = 0.65
    # Audit metadata
    fitted_from: dict[str, Any] = field(default_factory=dict)

    def as_dict(self) -> dict[str, Any]:
        return {k: round(v, 5) if isinstance(v, float) else v for k, v in self.__dict__.items()}


def segmented_solo_ms_v4(
    route: str,
    b: dict[str, int],
    sc: InterfaceScalarsV4,
    solo_time_scale: float = 1.0,
) -> float:
    """Component 1 + Component 5 solo work (excl. Huffman scan) separating RunsFallback vs Column."""
    n = float(b["n"])
    rec = float(b["records"])
    out = float(b["out"])
    exp_b = float(rle1_expand_bytes(b))
    quads = float(b.get("quads", 0))

    if route == "seg_col":
        work_ns = sc.c_col_n_ns * n
    else:
        work_ns = sc.c_runs_n_ns * n + sc.c_runs_rec_ns * rec
        if route == "seg_refused":
            work_ns += sc.c_within_cap_ns_per_n * n

    work_ns += sc.c_seg_crc_ns_per_byte * out
    work_ns += sc.c_rle1_expand_ns_per_b * exp_b + sc.c_rle1_quad_ns * quads
    return (work_ns * solo_time_scale) / 1e6


def caller_demand_ms_v4(
    contract: str,
    sink: str,
    out_bytes: int,
    sc: InterfaceScalarsV4,
    *,
    consume_us: float = 0.0,
    is_full: bool = True,
    read_copy_scale: float = 1.0,
    solo_time_scale: float = 1.0,
) -> tuple[float, float, float]:
    """Return (handover_ms, hash_total_ms, read_copy_ms) without double-counting handover + hash."""
    gb = out_bytes / 1e9
    if contract in ("whole", "one"):
        return 0.0, 0.0, 0.0
    if sink == "none":
        return 0.0, 0.0, 0.0
    if sink == "ends":
        h_ns = sc.handover_stream_ns_per_b if contract == "stream" else sc.handover_pool_ns_per_b
        return (out_bytes * h_ns * solo_time_scale) / 1e6, 0.0, 0.0
    if sink in ("hash", "slow_hash"):
        # Bug 2 fix: c_hash_l3_ms_per_gb is the TOTAL caller delivery + hash cost (handover = 0.0 here)
        hash_ms = gb * sc.c_hash_l3_ms_per_gb * solo_time_scale
        if consume_us > 0.0 and is_full:
            hash_ms += consume_us / 1e3
        copy_ms = 0.0
        if contract == "inmem_read":
            copy_ms = gb * sc.c_read_copy_ms_per_gb * read_copy_scale * solo_time_scale
        return 0.0, hash_ms, copy_ms
    raise ValueError(f"Unknown sink: {sink!r}")


def first_touch_ms_v4(
    contract: str,
    engine: str,
    out_bytes: int,
    sc: InterfaceScalarsV4,
    *,
    kernel_touch_scale: float = 1.0,
    solo_time_scale: float = 1.0,
) -> float:
    """Component 6: fresh output-page fault/zeroing work (0 for reused pool buffers)."""
    if contract != "whole":
        return 0.0
    gb = out_bytes / 1e9
    rate = sc.c_first_touch_direct_ms_per_gb if engine == "direct" else sc.c_first_touch_ms_per_gb
    return gb * rate * kernel_touch_scale * solo_time_scale
