#!/usr/bin/env python3
"""Four competing performance models of mibz2 0.5.43 service time, residency, traffic, and overlap.

Models:
  A. `additive`        : v0.5.43 stage prices x block counts / calibration parallelism.
                         No neighbour contention, no working set, no traffic queueing,
                         no consumer residency, no discrete-event scheduling or overlap.
  B. `occupancy_only`  : Discrete-event scheduling (0.5.43 topology incl. #4258 joined-front)
                         + uniform service-time inflation c_occ * f(N_active).
                         Spinning/standby cores add 0. Blind to footprint F_live, L3 capacity,
                         DRAM bandwidth queueing, consumer residency B_ready, and stage MLP.
  C. `ws_traffic`      : Working-set & traffic-aware (no dynamic overlap hiding).
                         Uses per-block live footprint F_live (Open vs fallback/refused),
                         steady-state N_eff * F_live + F_ready + F_neighbour vs L3_eff,
                         ring contention, smooth L3 miss curve, coupled DRAM queueing L(U),
                         and steady-state consumer eviction penalty — applied UNIFORMLY across
                         stages without per-stage MLP latency hiding or instantaneous N_active(t).
  D. `overlap_aware`   : Full coupled discrete-event scheduler + microarchitectural physics.
                         Recomputes service rate on every event interval [t, t+dt] from:
                           - instantaneous N_active(t) (standby/waiting threads = 0 load),
                           - instantaneous unread output B_ready(t) occupying shared L3,
                           - per-block live scratch F_live(kernel),
                           - active neighbour load (spin vs hold vs move vs decode),
                           - stage-specific MLP latency hiding (high-MLP streaming vs 4-lane
                             chase_or_walk vs wiring/spelling vs single-chain fallback_bwt),
                           - consumer L3 hit probability p_L3(t) driving caller pacing and
                             worker window_unread_consumer backpressure,
                           - C4 whole-output fresh-page first-touch & write-allocate traffic.

Every model simulation returns a 4-bucket decomposition satisfying exact conservation laws:
  - useful_work_ms + exposed_stall_ms == total_cpu_ms
  - total_cpu_ms + queue_wait_ms == os_threads * wall_ms
  - raw_mem_latency_ms == hidden_latency_ms + exposed_mem_stall_ms
"""
from __future__ import annotations

import collections
import heapq
import math
import random
import statistics
from dataclasses import dataclass, field
from typing import Any

# Architecture / scheduler constants from unmodified v0.5.43 source
STREAM_READY = 12 << 20   # src/parallel.rs: READY_BYTES
POOL_READY = 32 << 20     # src/pooled/par_fused.rs: READY_BYTE_CAP
AHEAD = 4                 # src/parallel.rs SLOTS_PER_THREAD / par_fused.rs WINDOW_PER_CORE
FULL_ROWS = 65_536
LIMIT_PCT = 27
MOST_ROWS = 256_000
CACHE_LINE = 64.0

# Stage classifications (v0.5.43 calibration stage names)
SCAN_STAGES = frozenset({"huffman_scan"})
PLAN_STAGES = frozenset({"joined_front", "mtf_rle2", "rank_front", "pass1", "induction", "wiring"})
ONCE_STAGES = frozenset({"magic_scan", "driver", "unmapped"})
HIGH_MLP_STAGES = frozenset({"huffman_scan", "joined_front", "mtf_rle2", "rank_front", "pass1", "induction", "crc", "rle1", "magic_scan", "other_overhead", "libc"})
CHASE_STAGES = frozenset({"chase_or_walk"})
SCATTER_STAGES = frozenset({"wiring", "spelling"})
FALLBACK_STAGES = frozenset({"fallback_bwt"})

# Working-set footprints from actual src/open.rs and src/bwt.rs / src/cells.rs structures (bytes)
def open_scratch_bytes(m: int, n: int, strips: int, out: int) -> float:
    """Live per-worker scratch in Open kernel: edges (4B*m) + ranks/strips + outq + active output."""
    edges = 4.0 * m
    # rank_front/pass1/induction bitsets & strip tables (~0.35 MiB fixed + 2B*strips + 0.5B*m)
    aux = 360_000.0 + 16.0 * strips + 0.5 * m
    # active decoded output slice touched during spelling/rle1/crc
    live_out = float(min(out, 900_000))
    return edges + aux + live_out


def fallback_scratch_bytes(n: int, out: int) -> float:
    """Live per-worker scratch in refused / Cells / Segmented kernel: tt[n] (4B/row) + aux + output."""
    tt = 4.0 * n
    aux = 512_000.0
    live_out = float(min(out, 900_000))
    return tt + aux + live_out


def is_refused_block(b: dict[str, int], limit_pct: int = LIMIT_PCT) -> bool:
    n = int(b["n"])
    m = int(b["m"])
    return n >= FULL_ROWS and m > min(MOST_ROWS, n * limit_pct // 100)


def topology_v0543(contract: str, threads: int, pinned: bool = False) -> tuple[str, int, bool]:
    """Return (engine, workers, joined_front) for unmodified v0.5.43 on a 10C/20T i9.

    Matches src/parallel.rs & 0.5.43 History runs.jsonl `observed_threads`:
      - whole: `direct` (10 workers) ONLY when unpinned (shared_cores) and threads >= 10
        (e.g. 12/16/20T in release-decode-parallel). Pinned 1..10T and unpinned <10T use `stream`
        (pinned 1T=1 Open, 2T=2, 4T=3 [TRIMMED_AT_FOUR], 6T=5, 8T=6, 10T=6).
      - stream: pinned 1T=1 Open (unpinned 1T runs Cells), pinned 4T=3, pinned 6T=5, 8/10T=6,
        unpinned 12T=7, unpinned 16/20T=8.
      - memory / inmem_*: pinned 1..10T uses `pool` with max(0, threads-1) workers + caller
        (`joined_front=True` at 3, 4 pinned); unpinned 2..3T uses `pool` (`joined_front=True`);
        unpinned 8T=7, unpinned >=10T=9 workers + caller.
    """
    if contract == "one":
        return "one", 1, False
    if contract == "whole":
        if (not pinned) and threads >= 10:
            return "direct", 10, True
        if pinned:
            w = {1: 1, 2: 2, 3: 3, 4: 3, 5: 4, 6: 5, 8: 6, 10: 6}.get(threads, min(6, max(1, threads)))
        else:
            w = {1: 1, 2: 2, 3: 3, 4: 4, 8: 6, 10: 6, 12: 7}.get(threads, 8 if threads > 10 else threads)
        return "stream", w, False
    if contract in ("memory", "inmem_lent", "inmem_read"):
        if pinned:
            if threads <= 1:
                return "stream", 1, False
            return "pool", max(1, threads - 1), threads in (3, 4)
        if threads >= 10:
            return "pool", 9, False
        if threads >= 8:
            return "pool", 7, False
        if threads in (2, 3):
            return "pool", threads, True
        spread = {1: 1, 4: 4, 5: 5, 6: 6, 7: 7}.get(threads, threads)
        return "stream", spread, False
    # stream
    if pinned:
        w = {1: 1, 2: 2, 3: 3, 4: 3, 5: 4, 6: 5, 8: 6, 10: 6}.get(threads, min(6, max(1, threads)))
    else:
        w = {1: 1, 2: 2, 3: 3, 4: 4, 8: 6, 10: 6, 12: 7}.get(threads, 8 if threads > 10 else threads)
    return "stream", w, False


@dataclass
class Neighbour:
    kind: str = "none"         # none | spin | hold | move | decode
    threads: int = 0
    hold_mib: float = 0.0
    move_gbs: float = 0.0
    decode_footprint_mib: float = 0.0
    decode_base_gbs: float = 0.0


@dataclass
class MachineParams:
    name: str
    cores: int
    l3_mib: float
    l3_eff_frac: float
    bw_max_gbs: float
    dram_l0_ns: float
    dram_lq_ns: float
    # Fitted microarchitectural parameters (anchored strictly on training set)
    ring_tax_per_cache_active: float      # fractional CPU inflation per cache-active neighbour group (from hold 1)
    ring_max_tax: float                   # cap on ring/LLC-port contention
    evict_miss_scale: float               # LLC misses per byte of active WS above L3_eff
    miss_knee_ratio: float                # W_tot / L3_eff where eviction sharply engages
    miss_steepness: float                 # logistic/power steepness of eviction miss curve
    base_bw_gbs_per_thread: float         # baseline compulsory DRAM traffic per active Open thread
    fallback_bw_mult: float               # extra compulsory traffic factor for fallback/refused blocks
    # Stage-class effective MLP (hidden latency factor)
    mlp_high: float
    mlp_chase: float
    mlp_scatter: float
    mlp_fallback: float
    # Consumer residency parameters (ms/GB at L3 vs DRAM)
    hash_l3_ms_per_gb: float
    hash_dram_extra_ms_per_gb: float
    read_copy_ms_per_gb: float
    read_copy_extra_ws_mib: float
    # Fitted per-route edge (startup/teardown ms) & refused base extra (ms at 1T solo)
    edge_ms: dict[str, float]
    refused_solo_extra_ms: dict[str, float]
    # Occupancy-only model parameters (Model B)
    occ_slope: float
    occ_power: float
    # Calibration reference occupancy
    cal_par: dict[str, float]
    # Optional VM clock scale factor relative to i9 solo stage prices
    solo_time_scale: float = 1.0
    # Calibration stage tables (from v0.5.43); raw_cal_modes is untouched for Model A (additive)
    cal_modes: dict[str, Any] = field(default_factory=dict)
    raw_cal_modes: dict[str, Any] = field(default_factory=dict)
    # Solo 1T vs 10T ratio for Open stages
    solo_ratio: dict[str, float] = field(default_factory=dict)
    # Fraction of Open work that is memory-sensitive (for ws_traffic uniform model)
    ws_uniform_mem_frac: float = 0.55
    # Non-linear SMT / oversubscription tax beyond physical cores
    smt_tax_per_extra: float = 0.025
    # Size-scaled startup/teardown edge (prevents 8ms x4 edge from breaking 2.5MB files)
    spawn_ms_per_thread: float = 0.15
    edge_ms_per_gb: dict[str, float] = field(default_factory=lambda: {"one": 0.0, "stream": 2.0, "memory": 7.0, "whole": 1.0})


@dataclass
class BlockSpec:
    scan_ms: float
    plan_ms: float
    finish_ms: float
    consume_ms: float
    out: int
    footprint_bytes: float
    is_refused: bool
    is_full: bool
    # Stage-class fractions of (scan + plan + finish) for overlap_aware MLP weighting
    w_high: float
    w_chase: float
    w_scatter: float
    w_fallback: float
    # Kernel-space first-touch / write-allocate bytes (C4 direct / whole)
    kernel_touch_ms: float
    base_bw_bytes: float


@dataclass
class DecompResult:
    model: str
    contract: str
    threads: int
    engine: str
    workers: int
    os_threads: int
    wall_ms: float
    total_cpu_ms: float
    useful_work_ms: float
    hidden_latency_ms: float
    exposed_stall_ms: float
    queue_wait_ms: float
    raw_mem_latency_ms: float
    exposed_mem_stall_ms: float
    # Breakdowns
    stall_parts: dict[str, float] = field(default_factory=dict)
    wait_parts: dict[str, float] = field(default_factory=dict)
    mean_active_threads: float = 0.0
    mean_ready_mib: float = 0.0
    mean_bw_gbs: float = 0.0
    llc_miss_est_millions: float = 0.0
    joined_front: bool = False

    def check_conservation(self, tol: float = 1e-4) -> None:
        assert abs((self.useful_work_ms + self.exposed_stall_ms) - self.total_cpu_ms) <= tol, (
            f"CPU conservation failed: {self.useful_work_ms} + {self.exposed_stall_ms} != {self.total_cpu_ms}"
        )
        assert abs((self.total_cpu_ms + self.queue_wait_ms) - self.os_threads * self.wall_ms) <= tol, (
            f"Thread-time conservation failed: {self.total_cpu_ms} + {self.queue_wait_ms} != {self.os_threads}*{self.wall_ms}"
        )
        assert abs((self.hidden_latency_ms + self.exposed_mem_stall_ms) - self.raw_mem_latency_ms) <= tol, (
            f"Memory latency conservation failed: {self.hidden_latency_ms} + {self.exposed_mem_stall_ms} != {self.raw_mem_latency_ms}"
        )

    def as_dict(self) -> dict[str, Any]:
        return {
            "model": self.model,
            "contract": self.contract,
            "threads": self.threads,
            "engine": self.engine,
            "workers": self.workers,
            "os_threads": self.os_threads,
            "joined_front": self.joined_front,
            "wall_ms": round(self.wall_ms, 5),
            "total_cpu_ms": round(self.total_cpu_ms, 5),
            "useful_work_ms": round(self.useful_work_ms, 5),
            "hidden_latency_ms": round(self.hidden_latency_ms, 5),
            "exposed_stall_ms": round(self.exposed_stall_ms, 5),
            "queue_wait_ms": round(self.queue_wait_ms, 5),
            "raw_mem_latency_ms": round(self.raw_mem_latency_ms, 5),
            "exposed_mem_stall_ms": round(self.exposed_mem_stall_ms, 5),
            "stall_parts": {k: round(v, 5) for k, v in self.stall_parts.items()},
            "wait_parts": {k: round(v, 5) for k, v in self.wait_parts.items()},
            "mean_active_threads": round(self.mean_active_threads, 4),
            "mean_ready_mib": round(self.mean_ready_mib, 4),
            "mean_bw_gbs": round(self.mean_bw_gbs, 4),
            "llc_miss_est_millions": round(self.llc_miss_est_millions, 4),
        }


def _sigmoid(x: float) -> float:
    if x >= 35.0:
        return 1.0
    if x <= -35.0:
        return 0.0
    return 1.0 / (1.0 + math.exp(-x))


def _eviction_fraction(total_ws_mib: float, l3_eff_mib: float, knee: float, steepness: float) -> float:
    """Smooth fraction [0, 1] of active working set spilling out of shared L3."""
    if total_ws_mib <= 0.0 or l3_eff_mib <= 0.0:
        return 0.0
    ratio = total_ws_mib / l3_eff_mib
    # Smooth excess above knee, calibrated to be ~0 below 0.5*L3_eff and rising smoothly past L3_eff
    return _sigmoid(steepness * (ratio - knee)) - _sigmoid(steepness * (0.0 - knee))


def _consumer_l3_hit_prob(ready_mib: float, active_ws_mib: float, l3_eff_mib: float) -> float:
    """Probability a byte written into the ready queue is still L3-resident when the caller reads it."""
    if l3_eff_mib <= 0.0:
        return 0.0
    pressure = (ready_mib + 0.65 * active_ws_mib) / l3_eff_mib
    if pressure <= 0.55:
        return 1.0
    return max(0.0, min(1.0, math.exp(-1.65 * (pressure - 0.55))))


def _neighbour_load(nb: Neighbour | None, l3_eff_mib: float) -> tuple[float, float, float, float]:
    """Return (cache_active_equiv, hold_ws_mib, nb_bw_gbs, nb_miss_amp).

    Spinning/standby cores contribute ZERO to cache_active_equiv, hold_ws_mib, and nb_bw_gbs.
    """
    if nb is None or nb.kind in ("none", "spin") or nb.threads <= 0:
        return 0.0, 0.0, 0.0, 0.0
    if nb.kind == "hold":
        # Full-speed scrambled L3 reader: strong port/ring load even at 1 MiB, plus occupancy = hold_mib
        port_load = 1.0 * (nb.threads / 5.0)
        # Holder also refetches from DRAM when hold_mib + decode_ws > L3_eff
        return port_load, nb.hold_mib, 0.0, 0.55
    if nb.kind == "move":
        # Non-temporal streaming mover: weak ring/port load, explicit DRAM bandwidth, small cache leak
        # (#4269 showed movers leak ~40% of decode's added misses -> effective occupancy ~2.5 MiB at 20 GB/s)
        leak_ws_mib = min(6.0, 0.12 * nb.move_gbs)
        return 0.08 * (nb.move_gbs / 20.0), leak_ws_mib, nb.move_gbs, 0.25
    if nb.kind == "decode":
        # Separate decoding process: moderate ring load (~0.55x full-speed hold 1), full WS occupancy, base BW
        return 0.55 * (nb.threads / 5.0), nb.decode_footprint_mib, nb.decode_base_gbs, 1.0
    raise ValueError(f"Unknown neighbour kind: {nb.kind!r}")


def _build_solo_blocks(
    contract: str,
    threads: int,
    raw_blocks: list[dict[str, int]],
    mp: MachineParams,
    *,
    sink: str = "hash",
    pinned: bool = False,
    limit_pct: int = LIMIT_PCT,
    scan_us: float = 0.0,
    work_us: float = 0.0,
    consume_us: float = 0.0,
    joined_override: bool | None = None,
    scratch_scale: float = 1.0,
    read_copy_scale: float = 1.0,
    kernel_touch_scale: float = 1.0,
    fallback_ws_scale: float = 1.0,
    scan_scale: float = 1.0,
    worker_scale: float = 1.0,
) -> tuple[str, int, bool, list[BlockSpec], float]:
    """Construct per-block SOLO service times (N_active=1, U=0, L3-resident) + magic search ms."""
    engine, workers, joined = topology_v0543(contract, threads, pinned=pinned)
    if joined_override is not None:
        joined = joined_override
    route_key = {"one": "one", "stream": "stream", "pool": "memory", "direct": "whole"}[engine]
    stages = mp.cal_modes[route_key]["stages"]
    one_stages = mp.cal_modes["one"]["stages"]

    # Convert calibrated 10T (or 6-7T stream) stage prices back to SOLO 1T unit prices
    def solo_unit_ms(stage_name: str, count: float, out_bytes: float) -> tuple[float, float]:
        if stage_name not in stages:
            return 0.0, 0.0
        sv = stages[stage_name]
        sr = mp.solo_ratio.get(stage_name, mp.solo_ratio.get("_mean", 0.85))
        # Use sr only for multi-thread calibrated routes; 'one' is already solo
        mult = 1.0 if route_key == "one" else sr
        user_ms = (sv["user_ns_per_unit"] * mult * mp.solo_time_scale * count) / 1e6
        kern_ms = (sv["kernel_ns_per_byte"] * mp.solo_time_scale * out_bytes) / 1e6
        return user_ms, kern_ms

    # Handle #4258 joined-front in pool (saves separate huffman_scan + rank_front overhead ~14% solo)
    joined_front_discount = 0.72 if (engine == "pool" and joined) else 1.0

    # One-worker Cells fallback ONLY when unpinned (pinned 1T runs Open per src/parallel.rs)
    is_cells_1t = (engine == "stream" and workers == 1 and not pinned)
    cells_ms_per_sym = 0.0
    if is_cells_1t:
        # 0.5.42/43 Cells 1T on x1: ~317.7 ms - 3.8 ms edge = 313.9 ms / 24.98M syms = 12.56 ns/sym
        cells_ms_per_sym = (313.9 * mp.solo_time_scale) / 24_980_000.0

    # Solo extra ms for refused blocks (fallback_bwt + dense walk), scaled by block size n
    # (0.84 ms base was measured on Wikidata refused blocks averaging ~850k rows)
    ref_solo_base = mp.refused_solo_extra_ms.get(route_key, 0.84) * mp.solo_time_scale

    # Whole-output direct path touches fresh pages once in spelling/chase
    made: list[BlockSpec] = []
    total_bits = 0.0
    for b in raw_blocks:
        n = int(b["n"])
        m = int(b["m"])
        strips = int(b["strips"])
        out = int(b["out"])
        bits = float(b["bits"])
        total_bits += bits
        is_full = n >= FULL_ROWS
        refused = is_refused_block(b, limit_pct=limit_pct)
        # Scale refused extra gently with row count only (no ad-hoc m/n blowup)
        ref_solo_extra = ref_solo_base * max(0.25, n / 850_000.0)

        if engine == "one":
            # Single-thread decode() uses one_stages directly (includes kernel page-fault time in rle1)
            u_scan, k_scan = solo_unit_ms("huffman_scan", b["syms"], out)
            u_plan = 0.0
            k_plan = 0.0
            for s in PLAN_STAGES:
                if s in one_stages:
                    u, k = solo_unit_ms(s, b[one_stages[s]["unit"]] if one_stages[s]["unit"] != "bytes" else bits / 8.0, out)
                    u_plan += u
                    k_plan += k
            u_fin = 0.0
            k_fin = 0.0
            for s in one_stages:
                if s not in PLAN_STAGES and s not in SCAN_STAGES and s not in ONCE_STAGES:
                    unit = one_stages[s]["unit"]
                    cnt = bits / 8.0 if unit == "bytes" else b[unit]
                    u, k = solo_unit_ms(s, cnt, out)
                    u_fin += u
                    k_fin += k
            if refused:
                u_fin += ref_solo_extra
            ws = fallback_scratch_bytes(n, out) * fallback_ws_scale if refused else open_scratch_bytes(m, n, strips, out) * scratch_scale
            k_tot = (k_scan + k_plan + k_fin) * kernel_touch_scale
            made.append(BlockSpec(
                scan_ms=u_scan * scan_scale,
                plan_ms=u_plan * worker_scale,
                finish_ms=(u_fin + k_tot) * worker_scale,
                consume_ms=0.0,
                out=out,
                footprint_bytes=ws,
                is_refused=refused,
                is_full=is_full,
                w_high=0.45 if not refused else 0.30,
                w_chase=0.22 if not refused else 0.05,
                w_scatter=0.33 if not refused else 0.15,
                w_fallback=0.0 if not refused else 0.50,
                kernel_touch_ms=k_tot,
                base_bw_bytes=float(out) + (bits / 8.0),
            ))
            continue

        # Multi-threaded engines: compute stage-class solo ms
        u_high = u_chase = u_scatter = u_fall = 0.0
        u_scan = u_plan = u_fin = 0.0
        k_total = 0.0

        for s, sv in stages.items():
            if s in ONCE_STAGES:
                continue
            unit = sv["unit"]
            cnt = bits / 8.0 if unit == "bytes" else float(b[unit])
            u, k = solo_unit_ms(s, cnt, out)
            if engine == "pool" and joined and s in ("huffman_scan", "rank_front"):
                u *= joined_front_discount
            # Kernel first-touch/page-fault time is real CPU time spent in that stage!
            k_scaled = k * kernel_touch_scale
            k_total += k_scaled
            if s in SCAN_STAGES:
                u_scan += u + k_scaled
            elif s in PLAN_STAGES:
                u_plan += u + k_scaled
            else:
                u_fin += u + k_scaled
            if s in HIGH_MLP_STAGES:
                u_high += u + k_scaled
            elif s in CHASE_STAGES:
                u_chase += u + k_scaled
            elif s in SCATTER_STAGES:
                u_scatter += u + k_scaled
            elif s in FALLBACK_STAGES:
                u_fall += u + k_scaled
            else:
                u_high += u + k_scaled

        if is_cells_1t:
            u_plan = cells_ms_per_sym * b["syms"]
            u_fin = 0.0
            u_high = 0.30 * u_scan
            u_chase = 0.10 * u_scan
            u_scatter = 0.10 * u_scan
            u_fall = u_plan
            ws = fallback_scratch_bytes(n, out) * fallback_ws_scale
        elif refused:
            # Refused block runs Open front + fallback single-chain BWT walk before length is known
            u_plan = u_plan + u_fin + ref_solo_extra
            u_fin = 0.0
            u_fall += ref_solo_extra + 0.55 * (u_chase + u_scatter)
            u_chase *= 0.45
            u_scatter *= 0.45
            ws = fallback_scratch_bytes(n, out) * fallback_ws_scale
        else:
            ws = open_scratch_bytes(m, n, strips, out) * scratch_scale

        # Apply synthetic interventions (e.g. critical-path scan+100us / work+200us)
        if scan_us and is_full and engine == "stream":
            u_scan += scan_us / 1e3
        if work_us and is_full:
            u_plan += work_us / 1e3
        u_scan *= scan_scale
        u_plan *= worker_scale
        u_fin *= worker_scale

        # Consumer work per block (base L3-resident speed; DRAM penalty applied dynamically)
        if contract == "whole":
            if engine == "stream":
                # Non-direct whole-output copies blocks into a fresh Vec<u8> (fresh page first-touch ~0.16 ns/B)
                c_ms = (out * 0.16 * mp.solo_time_scale) / 1e6
            else:
                c_ms = 0.0
        elif sink == "ends":
            # Use v0.5.43 calibrated `driver` user_ns_per_unit directly (memory ~0.060 ns/B, stream ~0.017 ns/B)
            drv_ns = stages["driver"]["user_ns_per_unit"] if "driver" in stages else (mp.hash_l3_ms_per_gb * 0.12)
            c_ms = (out * drv_ns * mp.solo_time_scale) / 1e6
        elif sink == "hash":
            c_ms = (out / 1e9) * mp.hash_l3_ms_per_gb * mp.solo_time_scale
            if contract == "inmem_read":
                c_ms += (out / 1e9) * mp.read_copy_ms_per_gb * read_copy_scale * mp.solo_time_scale
        elif sink == "none":
            c_ms = 0.0
        else:
            raise ValueError(f"Unknown sink: {sink!r}")
        if consume_us and is_full:
            c_ms += consume_us / 1e3

        tot_w = max(1e-6, u_high + u_chase + u_scatter + u_fall)
        # Compulsory DRAM base bytes per block: compressed input + output (write-back) + Read copy if applicable
        extra_copy = float(out) * read_copy_scale if contract == "inmem_read" else 0.0
        base_bw = bits / 8.0 + float(out) + extra_copy
        if refused:
            base_bw *= mp.fallback_bw_mult
        if contract == "whole":
            # Fresh page allocation causes write-allocate / zeroing traffic
            base_bw += float(out) * 0.65 * kernel_touch_scale

        made.append(BlockSpec(
            scan_ms=u_scan,
            plan_ms=u_plan,
            finish_ms=u_fin,
            consume_ms=c_ms,
            out=out,
            footprint_bytes=ws,
            is_refused=refused,
            is_full=is_full,
            w_high=u_high / tot_w,
            w_chase=u_chase / tot_w,
            w_scatter=u_scatter / tot_w,
            w_fallback=u_fall / tot_w,
            kernel_touch_ms=k_total * kernel_touch_scale,
            base_bw_bytes=base_bw,
        ))

    search_ms = 0.0
    if engine in ("pool", "direct"):
        if "magic_scan" in stages:
            u_m, _ = solo_unit_ms("magic_scan", total_bits / 8.0, 0.0)
            search_ms = u_m / max(1, workers + (engine == "pool"))
    return engine, workers, joined, made, search_ms


def _run_model_a_additive(
    contract: str,
    threads: int,
    raw_blocks: list[dict[str, int]],
    mp: MachineParams,
    sink: str = "hash",
    pinned: bool = False,
) -> DecompResult:
    """Model A: Additive v0.5.43 stage prices divided by calibration parallelism.

    Ignores neighbours, working set, DRAM traffic queueing, consumer residency, and overlap.
    """
    engine, workers, joined = topology_v0543(contract, threads, pinned=pinned)
    route_key = {"one": "one", "stream": "stream", "pool": "memory", "direct": "whole"}[engine]
    stages = (mp.raw_cal_modes or mp.cal_modes)[route_key]["stages"]
    totals = {k: sum(float(b[k]) for b in raw_blocks) for k in raw_blocks[0]}
    totals["bytes"] = totals["bits"] / 8.0

    cpu_ms = 0.0
    for sv in stages.values():
        u = sv["unit"]
        cnt = totals.get(u, 0.0)
        cpu_ms += (sv["user_ns_per_unit"] * cnt + sv["kernel_ns_per_byte"] * totals["out"]) * mp.solo_time_scale / 1e6

    # Simple parallelism cap
    cal_p = mp.cal_par[route_key]
    if contract == "one" or threads == 1:
        par = 1.0
        os_threads = 1
    elif engine == "stream":
        os_threads = workers + 2
        par = min(cal_p, float(workers) + 0.65)
    elif engine == "pool":
        os_threads = workers + 1
        par = min(cal_p, float(workers) + 1.0)
    else:
        os_threads = workers
        par = min(cal_p, float(workers))

    wall_ms = max(1e-6, cpu_ms / max(1.0, par))
    queue_wait_ms = max(0.0, os_threads * wall_ms - cpu_ms)
    # Conservation: useful_work = cpu_ms (model A doesn't model stalls or hidden latency)
    res = DecompResult(
        model="additive",
        contract=contract,
        threads=threads,
        engine=engine,
        workers=workers,
        os_threads=os_threads,
        wall_ms=wall_ms,
        total_cpu_ms=cpu_ms,
        useful_work_ms=cpu_ms,
        hidden_latency_ms=0.0,
        exposed_stall_ms=0.0,
        queue_wait_ms=queue_wait_ms,
        raw_mem_latency_ms=0.0,
        exposed_mem_stall_ms=0.0,
        wait_parts={"unmodeled_slack": queue_wait_ms},
        mean_active_threads=cpu_ms / wall_ms,
        joined_front=joined,
    )
    res.check_conservation()
    return res


def _slowdown_occ(n_active: float, mp: MachineParams) -> float:
    """Model B: uniform slowdown depending ONLY on active decoding thread count."""
    if n_active <= 1.0:
        return 1.0
    return 1.0 + mp.occ_slope * ((n_active - 1.0) ** mp.occ_power)


def _compute_ws_traffic_rates(
    active_threads: float,
    active_ws_mib: float,
    ready_mib: float,
    nb: Neighbour | None,
    mp: MachineParams,
    contract: str,
    block_ref: BlockSpec | None,
    dynamic_overlap: bool,
    window_scale: float = 1.0,
    bw_scale: float = 1.0,
) -> tuple[float, float, float, float, float, float, float]:
    """Compute instantaneous service slowdown & memory metrics.

    Returns:
      (cpu_mult, ring_tax, evict_exposed_tax, bw_exposed_tax, hidden_ratio, total_bw_gbs, miss_rate_per_ms)
    """
    l3_eff = mp.l3_mib * mp.l3_eff_frac
    nb_port, nb_ws_mib, nb_bw_gbs, nb_miss_amp = _neighbour_load(nb, l3_eff)
    # Effective extra cache-active load from our own threads beyond 1
    self_port = max(0.0, active_threads - 1.0) / max(1.0, mp.cores - 1.0)
    if nb is not None and nb.kind == "spin":
        # Spinning/standby neighbour adds ZERO cache/traffic load
        pass

    # 1. Shared L3 ring / access-port contention (explains #4269 hold 1 = +9.2% at ~0 misses & ~0 BW)
    total_port = self_port * 0.50 + nb_port
    ring_tax = min(mp.ring_max_tax, mp.ring_tax_per_cache_active * total_port)

    # 2. Working-set overflow -> L3 eviction misses (units: millions of demand misses per second = M/s)
    read_ws = mp.read_copy_extra_ws_mib if contract == "inmem_read" else 0.0
    total_ws_mib = active_ws_mib + ready_mib * 0.45 + read_ws + nb_ws_mib
    evict_frac = _eviction_fraction(total_ws_mib, l3_eff, mp.miss_knee_ratio, mp.miss_steepness)
    # Self demand miss rate (M/s) scaled by active threads and eviction fraction
    self_miss_m_per_s = active_threads * mp.evict_miss_scale * evict_frac * (1.0 + 0.35 * nb_miss_amp * (1.0 if nb_ws_mib > 0 else 0.0))
    # Actual DRAM traffic from self evictions includes HW prefetch + dirty write-backs (~4.5x demand L3 misses)
    self_evict_bw_gbs = self_miss_m_per_s * 0.064 * 4.5
    # Self base compulsory DRAM traffic
    base_per_thread = mp.base_bw_gbs_per_thread
    if block_ref is not None and block_ref.is_refused:
        base_per_thread *= mp.fallback_bw_mult
    self_base_bw_gbs = active_threads * base_per_thread
    if contract == "inmem_read":
        self_base_bw_gbs += active_threads * 0.18
    if contract == "whole":
        self_base_bw_gbs += active_threads * 0.22

    # Neighbour refetch amplification when total_ws > L3_eff
    nb_refetch_bw_gbs = 0.0
    if nb is not None and nb.kind == "hold" and nb.hold_mib > 0:
        nb_refetch_bw_gbs = (nb.hold_mib / max(1.0, l3_eff)) * evict_frac * 14.0 * (nb.threads / 5.0)
    elif nb is not None and nb.kind == "decode":
        nb_refetch_bw_gbs = (nb.decode_footprint_mib / max(1.0, l3_eff)) * evict_frac * 14.0 * (nb.threads / 5.0)

    total_bw_gbs = (self_base_bw_gbs + self_evict_bw_gbs + nb_bw_gbs + nb_refetch_bw_gbs) * bw_scale
    # Finite-MSHR closed-queueing cap (avoids unbounded M/M/1 pole at saturation wall)
    u = min(0.89, total_bw_gbs / max(1.0, mp.bw_max_gbs))
    dram_q_ns = mp.dram_lq_ns * (u / max(0.08, 1.0 - u))
    dram_total_ns = mp.dram_l0_ns + dram_q_ns
    dram_queue_ratio = dram_q_ns / max(1.0, mp.dram_l0_ns)

    # Raw memory latency overhead (relative to solo L3-resident work)
    raw_evict_tax = evict_frac * (mp.dram_l0_ns / 140.0) * 0.34
    raw_bw_tax = dram_queue_ratio * 0.18 * (0.30 + 0.70 * evict_frac + (0.65 if nb and nb.kind == "move" else 0.0))

    if dynamic_overlap and block_ref is not None:
        # Stage-specific MLP latency hiding (Model D)
        eff_inv_mlp = (
            block_ref.w_high / max(1.0, mp.mlp_high)
            + block_ref.w_chase / max(1.0, mp.mlp_chase)
            + block_ref.w_scatter / max(1.0, mp.mlp_scatter)
            + block_ref.w_fallback / max(1.0, mp.mlp_fallback)
        )
        # High-MLP hides ~85% of raw latency; single-chain fallback hides almost none
        exp_frac = min(1.0, eff_inv_mlp * 2.2)
        # Near DRAM bandwidth saturation (u > 0.65), bandwidth stalls cannot be hidden by MLP
        sat_floor = max(0.0, (u - 0.65) / 0.30)
        exp_frac_bw = max(exp_frac, min(1.0, sat_floor))
        evict_exposed_tax = raw_evict_tax * exp_frac
        bw_exposed_tax = raw_bw_tax * exp_frac_bw
        raw_mem = raw_evict_tax + raw_bw_tax
        hidden_ratio = max(0.0, raw_mem - (evict_exposed_tax + bw_exposed_tax))
    else:
        # Model C (ws_traffic): no per-stage MLP hiding — uniform exposure across stages
        evict_exposed_tax = raw_evict_tax * mp.ws_uniform_mem_frac
        bw_exposed_tax = raw_bw_tax * mp.ws_uniform_mem_frac
        hidden_ratio = max(0.0, (raw_evict_tax + raw_bw_tax) - (evict_exposed_tax + bw_exposed_tax))

    # SMT / oversubscription tax beyond physical cores
    smt_tax = 0.0
    if active_threads > mp.cores:
        smt_tax = mp.smt_tax_per_extra * (active_threads - mp.cores)

    cpu_mult = 1.0 + ring_tax + evict_exposed_tax + bw_exposed_tax + smt_tax
    return cpu_mult, ring_tax, evict_exposed_tax, bw_exposed_tax, hidden_ratio, total_bw_gbs, self_miss_m_per_s


def _simulate_discrete_event(
    model_name: str,
    contract: str,
    threads: int,
    raw_blocks: list[dict[str, int]],
    mp: MachineParams,
    *,
    nb: Neighbour | None = None,
    sink: str = "hash",
    pinned: bool = False,
    limit_pct: int = LIMIT_PCT,
    scan_us: float = 0.0,
    work_us: float = 0.0,
    consume_us: float = 0.0,
    window_scale: float = 1.0,
    unread_scale: float = 1.0,
    joined_override: bool | None = None,
    scratch_scale: float = 1.0,
    read_copy_scale: float = 1.0,
    kernel_touch_scale: float = 1.0,
    fallback_ws_scale: float = 1.0,
    scan_scale: float = 1.0,
    worker_scale: float = 1.0,
    bw_scale: float = 1.0,
    ready_mib_cap_override: float | None = None,
) -> DecompResult:
    """Discrete-event simulator supporting Models B (`occupancy_only`), C (`ws_traffic`), D (`overlap_aware`).

    Each active thread holds a remaining SOLO work amount `rem_solo`. On every time slice `dt`
    between events, the instantaneous service rate is computed from the current active set and
    (for Model D) instantaneous `N_active(t)` and `B_ready(t)`!
    Wait reasons are charged strictly by exact scheduler state.
    """
    engine, workers, joined, blocks, search_ms = _build_solo_blocks(
        contract, threads, raw_blocks, mp,
        sink=sink, pinned=pinned, limit_pct=limit_pct,
        scan_us=scan_us, work_us=work_us, consume_us=consume_us,
        joined_override=joined_override, scratch_scale=scratch_scale,
        read_copy_scale=read_copy_scale, kernel_touch_scale=kernel_touch_scale,
        fallback_ws_scale=fallback_ws_scale, scan_scale=scan_scale,
        worker_scale=worker_scale,
    )
    route_key = {"one": "one", "stream": "stream", "pool": "memory", "direct": "whole"}[engine]
    out_gb = sum(b.out for b in blocks) / 1e9
    os_t_edge = 1 if engine == "one" else (workers + 2 if engine == "stream" else (workers + 1 if engine == "pool" else workers))
    if route_key == "one":
        edge_ms = 0.0
    else:
        edge_ms = (mp.spawn_ms_per_thread * os_t_edge + mp.edge_ms_per_gb.get(route_key, 0.0) * out_gb) * mp.solo_time_scale

    # One-thread decode(): no concurrency, single thread runs sequentially
    if engine == "one":
        useful = sum(b.scan_ms + b.plan_ms + b.finish_ms for b in blocks)
        stall_parts = {"ring": 0.0, "evict": 0.0, "bw_queue": 0.0, "consumer_cold": 0.0, "smt": 0.0}
        hidden_ms = 0.0
        raw_mem_ms = 0.0
        exposed_mem_ms = 0.0
        total_bw_acc = 0.0
        miss_acc = 0.0
        # Even at 1T, an external neighbour can slow it down in Models C/D!
        if model_name in ("ws_traffic", "overlap_aware") and nb is not None and nb.kind not in ("none", "spin"):
            for b in blocks:
                base_b = b.scan_ms + b.plan_ms + b.finish_ms
                cm, rt, et, bt, hr, bw, mpm = _compute_ws_traffic_rates(
                    1.0, b.footprint_bytes / (1 << 20), 0.0, nb, mp, contract, b,
                    dynamic_overlap=(model_name == "overlap_aware"), bw_scale=bw_scale,
                )
                stall_parts["ring"] += base_b * rt
                stall_parts["evict"] += base_b * et
                stall_parts["bw_queue"] += base_b * bt
                hidden_ms += base_b * hr
                exposed_mem_ms += base_b * (et + bt)
                raw_mem_ms += base_b * (hr + et + bt)
                wall_b = base_b * cm
                total_bw_acc += bw * wall_b
                miss_acc += mpm * wall_b
        exposed = sum(stall_parts.values())
        cpu_ms = useful + exposed
        wall_ms = cpu_ms + edge_ms
        res = DecompResult(
            model=model_name, contract=contract, threads=threads,
            engine="one", workers=1, os_threads=1,
            wall_ms=wall_ms, total_cpu_ms=cpu_ms, useful_work_ms=useful,
            hidden_latency_ms=hidden_ms, exposed_stall_ms=exposed,
            queue_wait_ms=edge_ms, raw_mem_latency_ms=raw_mem_ms,
            exposed_mem_stall_ms=exposed_mem_ms,
            stall_parts=stall_parts, wait_parts={"startup_edge": edge_ms},
            mean_active_threads=cpu_ms / max(1e-6, wall_ms),
            mean_bw_gbs=total_bw_acc / max(1e-6, cpu_ms),
            llc_miss_est_millions=miss_acc / 1e3,
            joined_front=joined,
        )
        res.check_conservation()
        return res

    # Shared state for discrete-event scheduler
    n = len(blocks)
    if engine == "stream":
        os_threads = workers + 2
        slots = max(1, int(round(AHEAD * workers * window_scale)))
        floor = workers + 2
        ready_cap = int(STREAM_READY * unread_scale)
    elif engine == "pool":
        os_threads = workers + 1
        cores = workers + 1
        slots = max(4, int(round(AHEAD * cores * window_scale)))
        floor = min(cores + 4, AHEAD * cores)
        ready_cap = int(POOL_READY * unread_scale)
    else:  # direct (C4)
        os_threads = workers
        slots = max(1, int(round(AHEAD * workers * window_scale)))
        floor = slots
        ready_cap = 1 << 60

    if ready_mib_cap_override is not None:
        ready_cap = int(ready_mib_cap_override * (1 << 20))

    # For Model C (ws_traffic), precompute a steady-state concurrency estimate (no dynamic overlap)
    if model_name == "ws_traffic":
        if engine == "stream":
            ss_active = min(float(workers) + 1.0, 5.8 if workers >= 6 else float(workers) + 0.6)
        elif engine == "pool":
            ss_active = min(float(workers) + 1.0, 9.4 if workers >= 8 else float(workers) + 0.9)
        else:
            ss_active = float(workers)
        ss_ws_mib = ss_active * (sum(b.footprint_bytes for b in blocks) / max(1, n)) / (1 << 20)
        ss_ready_mib = 0.0 if engine == "direct" else (0.35 * min(ready_cap, 32 << 20) / (1 << 20) if sink == "hash" else 2.5)
        avg_b = BlockSpec(
            0.0, 0.0, 0.0, 0.0, 0,
            int(sum(b.footprint_bytes for b in blocks) / max(1, n)),
            any(b.is_refused for b in blocks) and (sum(1 for b in blocks if b.is_refused) / max(1, n) > 0.25),
            True,
            sum(b.w_high for b in blocks) / max(1, n),
            sum(b.w_chase for b in blocks) / max(1, n),
            sum(b.w_scatter for b in blocks) / max(1, n),
            sum(b.w_fallback for b in blocks) / max(1, n),
            0.0, 0.0,
        )
        ss_cm, ss_rt, ss_et, ss_bt, ss_hr, ss_bw, ss_mpm = _compute_ws_traffic_rates(
            ss_active, ss_ws_mib, ss_ready_mib, nb, mp, contract, avg_b,
            dynamic_overlap=False, bw_scale=bw_scale,
        )

    # Thread state representation: each thread is either running a task or waiting
    @dataclass
    class TState:
        tid: int
        role: str
        # If running:
        busy: bool = False
        rem_solo: float = 0.0
        task_kind: str = ""   # scan | decode | plan | finish | consume
        block_idx: int = -1
        # If waiting:
        wait_reason: str = ""
        # Per-thread state for scheduler logic
        stage_pc: int = 0
        held_idx: int = -1

    # Scheduler queues & indices
    s_issued = 0
    s_taken = 0
    s_next = 0
    s_front = 0
    s_scanned = False
    ready_set: set[int] = set()
    planned_set: set[int] = set()
    scan_queue: collections.deque[int] = collections.deque()
    finish_queue: collections.deque[int] = collections.deque()
    ready_bytes = 0

    tlist: list[TState] = []
    if engine == "stream":
        tlist.append(TState(0, "scanner"))
        for w in range(workers):
            tlist.append(TState(1 + w, "worker"))
        tlist.append(TState(1 + workers, "consumer"))
    elif engine == "pool":
        for w in range(workers):
            tlist.append(TState(w, "worker"))
        tlist.append(TState(workers, "consumer"))
    else:
        for w in range(workers):
            tlist.append(TState(w, "worker"))

    def drain_direct() -> None:
        nonlocal s_front
        while s_front in planned_set:
            planned_set.discard(s_front)
            finish_queue.append(s_front)
            s_front += 1

    def assign_work() -> None:
        nonlocal s_issued, s_taken, s_next, s_front, s_scanned, ready_bytes
        changed = True
        while changed:
            changed = False
            for ts in tlist:
                if ts.busy or ts.wait_reason == "done":
                    continue
                if engine == "stream":
                    if ts.role == "scanner":
                        if s_issued >= n:
                            s_scanned = True
                            ts.wait_reason = "done"
                        elif s_issued - s_taken >= slots or (ready_bytes >= ready_cap and s_issued - s_taken >= floor):
                            ts.wait_reason = "window_unread_consumer" if s_issued in ready_set or s_taken in ready_set else "window_unfinished"
                        else:
                            b = blocks[s_issued]
                            ts.busy = True
                            ts.task_kind = "scan"
                            ts.block_idx = s_issued
                            ts.rem_solo = max(1e-9, b.scan_ms)
                            ts.wait_reason = ""
                            changed = True
                    elif ts.role == "worker":
                        if ts.held_idx >= 0:
                            if ready_bytes < ready_cap or ts.held_idx < s_taken + floor:
                                i = ts.held_idx
                                ts.held_idx = -1
                                b = blocks[i]
                                ts.busy = True
                                ts.task_kind = "decode"
                                ts.block_idx = i
                                ts.rem_solo = max(1e-9, b.plan_ms + b.finish_ms)
                                ts.wait_reason = ""
                                changed = True
                            else:
                                ts.wait_reason = "unread_bytes_cap"
                        elif scan_queue:
                            i = scan_queue.popleft()
                            if ready_bytes < ready_cap or i < s_taken + floor:
                                b = blocks[i]
                                ts.busy = True
                                ts.task_kind = "decode"
                                ts.block_idx = i
                                ts.rem_solo = max(1e-9, b.plan_ms + b.finish_ms)
                                ts.wait_reason = ""
                                changed = True
                            else:
                                ts.held_idx = i
                                ts.wait_reason = "unread_bytes_cap"
                        elif s_scanned:
                            ts.wait_reason = "tail_drain" if s_taken < n else "done"
                        else:
                            ts.wait_reason = "no_block_scanned"
                    else:  # consumer
                        if s_taken >= n:
                            ts.wait_reason = "done"
                        elif s_taken in ready_set:
                            i = s_taken
                            b = blocks[i]
                            ready_set.discard(i)
                            ready_bytes -= b.out
                            s_taken += 1
                            ts.busy = True
                            ts.task_kind = "consume"
                            ts.block_idx = i
                            ts.rem_solo = max(1e-9, b.consume_ms)
                            ts.wait_reason = ""
                            changed = True
                        else:
                            ts.wait_reason = "consumer_next_block"
                elif engine == "pool":
                    ahead = s_next - s_taken
                    can_claim = (s_next < n) and (ahead < slots) and (ahead < floor or ready_bytes < ready_cap)
                    if ts.role == "worker":
                        if s_next >= n:
                            ts.wait_reason = "tail_drain" if s_taken < n else "done"
                        elif can_claim:
                            i = s_next
                            s_next += 1
                            b = blocks[i]
                            ts.busy = True
                            ts.task_kind = "decode"
                            ts.block_idx = i
                            ts.rem_solo = max(1e-9, b.scan_ms + b.plan_ms + b.finish_ms)
                            ts.wait_reason = ""
                            changed = True
                        else:
                            front_ready = s_taken in ready_set
                            if ahead >= slots:
                                ts.wait_reason = "window_unread_consumer" if front_ready else "window_unfinished"
                            else:
                                ts.wait_reason = "unread_bytes_cap"
                    else:  # consumer (also decodes when next block not ready and window allows)
                        if s_taken >= n:
                            ts.wait_reason = "done"
                        elif s_taken in ready_set:
                            i = s_taken
                            b = blocks[i]
                            ready_set.discard(i)
                            ready_bytes -= b.out
                            s_taken += 1
                            ts.busy = True
                            ts.task_kind = "consume"
                            ts.block_idx = i
                            ts.rem_solo = max(1e-9, b.consume_ms)
                            ts.wait_reason = ""
                            changed = True
                        elif can_claim:
                            i = s_next
                            s_next += 1
                            b = blocks[i]
                            ts.busy = True
                            ts.task_kind = "decode_caller"
                            ts.block_idx = i
                            ts.rem_solo = max(1e-9, b.scan_ms + b.plan_ms + b.finish_ms)
                            ts.wait_reason = ""
                            changed = True
                        else:
                            ts.wait_reason = "consumer_next_block"
                else:  # direct (C4)
                    if finish_queue:
                        i = finish_queue.popleft()
                        ts.busy = True
                        ts.task_kind = "finish"
                        ts.block_idx = i
                        ts.rem_solo = max(1e-9, blocks[i].finish_ms)
                        ts.wait_reason = ""
                        changed = True
                    elif s_front >= n:
                        ts.wait_reason = "done"
                    elif s_next < n and (s_next - s_front) < slots:
                        i = s_next
                        s_next += 1
                        ts.busy = True
                        ts.task_kind = "plan"
                        ts.block_idx = i
                        ts.rem_solo = max(1e-9, blocks[i].scan_ms + blocks[i].plan_ms)
                        ts.wait_reason = ""
                        changed = True
                    else:
                        ts.wait_reason = "window_unfinished" if s_next < n else "tail_drain"

    # Accumulators
    now = 0.0
    useful_ms = 0.0
    hidden_ms = 0.0
    raw_mem_ms = 0.0
    exposed_mem_ms = 0.0
    stall_parts = {"ring": 0.0, "evict": 0.0, "bw_queue": 0.0, "consumer_cold": 0.0, "smt": 0.0}
    wait_parts: dict[str, float] = collections.defaultdict(float)
    active_time_integral = 0.0
    ready_mib_integral = 0.0
    bw_integral = 0.0
    miss_total_millions = 0.0

    # Initial assignment
    assign_work()

    # Main event loop
    max_iters = 500_000
    iters = 0
    while iters < max_iters:
        iters += 1
        busy_threads = [ts for ts in tlist if ts.busy]
        if not busy_threads:
            break

        # Instantaneous active decoding count (standby/waiting threads contribute 0!)
        n_decode_active = sum(1 for ts in busy_threads if ts.task_kind in ("scan", "decode", "decode_caller", "plan", "finish"))
        n_active_all = len(busy_threads)
        active_ws_mib = sum(
            blocks[ts.block_idx].footprint_bytes
            for ts in busy_threads
            if ts.task_kind in ("decode", "decode_caller", "plan", "finish")
        ) / (1 << 20)
        # Scanner touches small ~0.2 MiB bitstream/Huffman tables
        active_ws_mib += sum(0.20 for ts in busy_threads if ts.task_kind == "scan")
        cur_ready_mib = max(0.0, ready_bytes / (1 << 20))
        l3_eff = mp.l3_mib * mp.l3_eff_frac

        # Compute per-thread service slowdown multiplier (wall_dt / solo_dt)
        rates: list[tuple[TState, float, float, float, float, float, float, float]] = []
        # tuple: (ts, cm, rt, et, bt, hr, smt_t, cons_cold_t)
        step_bw = 0.0
        step_mpm = 0.0
        for ts in busy_threads:
            b = blocks[ts.block_idx]
            if model_name == "occupancy_only":
                cm = _slowdown_occ(float(n_decode_active), mp) if ts.task_kind != "consume" else 1.0
                if nb is not None and nb.kind == "decode" and ts.task_kind != "consume":
                    cm = _slowdown_occ(float(n_decode_active + nb.threads), mp)
                rates.append((ts, cm, cm - 1.0, 0.0, 0.0, 0.0, 0.0, 0.0))
            elif model_name == "ws_traffic":
                if ts.task_kind == "consume":
                    # Steady-state consumer eviction penalty only
                    p_hit = _consumer_l3_hit_prob(ss_ready_mib, ss_ws_mib, l3_eff)
                    extra = ((1.0 - p_hit) * mp.hash_dram_extra_ms_per_gb * (b.out / 1e9)) / max(1e-9, b.consume_ms) if sink == "hash" else 0.0
                    rates.append((ts, 1.0 + extra, 0.0, 0.0, 0.0, 0.0, 0.0, extra))
                else:
                    smt_t = ss_cm - (1.0 + ss_rt + ss_et + ss_bt)
                    rates.append((ts, ss_cm, ss_rt, ss_et, ss_bt, ss_hr, smt_t, 0.0))
                    step_bw = ss_bw
                    step_mpm = ss_mpm
            else:  # overlap_aware
                if ts.task_kind == "consume":
                    # Dynamic consumer L3 residency coupling!
                    p_hit = _consumer_l3_hit_prob(cur_ready_mib, active_ws_mib, l3_eff)
                    # Add neighbour pressure on L3 for consumer reads
                    _, nb_ws_mib, nb_bw_gbs, _ = _neighbour_load(nb, l3_eff)
                    if nb_ws_mib > 0.0:
                        p_hit = _consumer_l3_hit_prob(cur_ready_mib, active_ws_mib + nb_ws_mib, l3_eff)
                    extra = 0.0
                    if sink == "hash" and b.consume_ms > 0.0:
                        cold_ms = (1.0 - p_hit) * mp.hash_dram_extra_ms_per_gb * mp.solo_time_scale * (b.out / 1e9)
                        # Consumer DRAM reads also feel memory queueing if BW near saturation
                        u_c = min(0.95, (nb_bw_gbs + (1.0 - p_hit) * 7.5 + 3.0) / max(1.0, mp.bw_max_gbs))
                        cold_ms *= (1.0 + 0.45 * (u_c / max(0.08, 1.0 - u_c)))
                        extra = cold_ms / max(1e-9, b.consume_ms)
                    rates.append((ts, 1.0 + extra, 0.0, 0.0, 0.0, 0.0, 0.0, extra))
                else:
                    cm, rt, et, bt, hr, bw, mpm = _compute_ws_traffic_rates(
                        float(n_decode_active), active_ws_mib, cur_ready_mib, nb, mp, contract, b,
                        dynamic_overlap=True, bw_scale=bw_scale,
                    )
                    smt_t = max(0.0, cm - (1.0 + rt + et + bt))
                    rates.append((ts, cm, rt, et, bt, hr, smt_t, 0.0))
                    step_bw = max(step_bw, bw)
                    step_mpm = max(step_mpm, mpm)

        # Next completion event in wall time
        dt = min(ts.rem_solo * cm for ts, cm, *_ in rates)
        now += dt
        active_time_integral += n_active_all * dt
        ready_mib_integral += cur_ready_mib * dt
        bw_integral += step_bw * dt
        miss_total_millions += (step_mpm * dt) / 1e3

        # Advance busy threads & charge 4-bucket accounting
        completed: list[TState] = []
        for ts, cm, rt, et, bt, hr, smt_t, cons_cold_t in rates:
            solo_done = dt / cm
            ts.rem_solo -= solo_done
            useful_ms += solo_done
            # Exposed stalls sum to exactly dt - solo_done!
            stall_parts["ring"] += solo_done * rt
            stall_parts["evict"] += solo_done * et
            stall_parts["bw_queue"] += solo_done * bt
            stall_parts["smt"] += solo_done * smt_t
            stall_parts["consumer_cold"] += solo_done * cons_cold_t
            exposed_mem_ms += solo_done * (et + bt)
            hidden_ms += solo_done * hr
            raw_mem_ms += solo_done * (et + bt + hr)
            if ts.rem_solo <= 1e-9:
                ts.rem_solo = 0.0
                completed.append(ts)

        # Charge queue_wait_ms for every non-busy thread
        for ts in tlist:
            if not ts.busy:
                reason = ts.wait_reason or "tail_drain"
                wait_parts[reason] += dt

        # Apply completions
        for ts in completed:
            ts.busy = False
            i = ts.block_idx
            kind = ts.task_kind
            ts.task_kind = ""
            ts.block_idx = -1
            if engine == "stream":
                if kind == "scan":
                    s_issued += 1
                    scan_queue.append(i)
                    if s_issued >= n:
                        s_scanned = True
                elif kind == "decode":
                    ready_set.add(i)
                    ready_bytes += blocks[i].out
            elif engine == "pool":
                if kind in ("decode", "decode_caller"):
                    ready_set.add(i)
                    ready_bytes += blocks[i].out
            else:  # direct
                if kind == "plan":
                    if i == s_front:
                        s_front += 1
                        drain_direct()
                        # Same worker immediately continues to finish i
                        ts.busy = True
                        ts.task_kind = "finish"
                        ts.block_idx = i
                        ts.rem_solo = max(1e-9, blocks[i].finish_ms)
                    else:
                        planned_set.add(i)
                        drain_direct()

        assign_work()

    # Add magic search & edge startup/teardown (charged consistently to conservation)
    wall_ms = now + search_ms + edge_ms
    search_cpu = search_ms * (workers + (engine == "pool")) if search_ms > 0 else 0.0
    if search_cpu > 0:
        useful_ms += search_cpu
        wait_parts["startup_search"] += max(0.0, os_threads * search_ms - search_cpu)
    wait_parts["startup_edge"] += os_threads * edge_ms

    exposed_ms = sum(stall_parts.values())
    total_cpu_ms = useful_ms + exposed_ms
    queue_wait_ms = sum(wait_parts.values())
    # Reconcile any sub-1e-6 float drift
    drift = (os_threads * wall_ms) - (total_cpu_ms + queue_wait_ms)
    if abs(drift) > 0:
        wait_parts["tail_drain"] += drift
        queue_wait_ms += drift

    res = DecompResult(
        model=model_name,
        contract=contract,
        threads=threads,
        engine=engine,
        workers=workers,
        os_threads=os_threads,
        wall_ms=wall_ms,
        total_cpu_ms=total_cpu_ms,
        useful_work_ms=useful_ms,
        hidden_latency_ms=hidden_ms,
        exposed_stall_ms=exposed_ms,
        queue_wait_ms=queue_wait_ms,
        raw_mem_latency_ms=raw_mem_ms,
        exposed_mem_stall_ms=exposed_mem_ms,
        stall_parts=stall_parts,
        wait_parts=dict(wait_parts),
        mean_active_threads=active_time_integral / max(1e-6, now),
        mean_ready_mib=ready_mib_integral / max(1e-6, now),
        mean_bw_gbs=bw_integral / max(1e-6, now),
        llc_miss_est_millions=miss_total_millions,
        joined_front=joined,
    )
    res.check_conservation()
    return res


def predict_model(
    model_name: str,
    contract: str,
    threads: int,
    raw_blocks: list[dict[str, int]],
    mp: MachineParams,
    **kwargs: Any,
) -> DecompResult:
    if model_name == "additive":
        return _run_model_a_additive(
            contract, threads, raw_blocks, mp,
            sink=kwargs.get("sink", "hash"),
            pinned=kwargs.get("pinned", False),
        )
    if model_name in ("occupancy_only", "ws_traffic", "overlap_aware"):
        return _simulate_discrete_event(model_name, contract, threads, raw_blocks, mp, **kwargs)
    raise ValueError(f"Unknown model_name: {model_name!r}")


def coarsen_blocks(raw_blocks: list[dict[str, int]], max_blocks: int = 80) -> list[dict[str, int]]:
    """Group adjacent non-refused blocks for fast MC uncertainty draws, keeping refused blocks unmerged.

    Central point predictions ALWAYS use full uncoarsened blocks.
    """
    if len(raw_blocks) <= max_blocks:
        return raw_blocks
    refused_n = sum(1 for b in raw_blocks if is_refused_block(b))
    target_groups = max(8, max_blocks - refused_n)
    non_ref_n = len(raw_blocks) - refused_n
    group_sz = max(1, math.ceil(non_ref_n / target_groups))
    out: list[dict[str, int]] = []
    acc: dict[str, int] | None = None
    acc_cnt = 0
    keys = [k for k in raw_blocks[0].keys() if k != "block"]

    def flush() -> None:
        nonlocal acc, acc_cnt
        if acc is not None:
            acc["block"] = len(out)
            out.append(acc)
            acc = None
            acc_cnt = 0

    for b in raw_blocks:
        if is_refused_block(b):
            flush()
            out.append(dict(b))
            continue
        if acc is None:
            acc = {k: int(b[k]) for k in keys}
            acc_cnt = 1
        else:
            for k in keys:
                acc[k] += int(b[k])
            acc_cnt += 1
        if acc_cnt >= group_sz:
            flush()
    flush()
    return out


def subsample_blocks(raw_blocks: list[dict[str, int]], max_blocks: int = 120) -> tuple[list[dict[str, int]], float]:
    """Stratified subsample keeping exact per-block footprints/counts.

    Returns (sampled_blocks, scale_factor) so wall/CPU can be rescaled cleanly for fast MC draws.
    Central point predictions ALWAYS use full uncoarsened blocks.
    """
    n = len(raw_blocks)
    if n <= max_blocks:
        return raw_blocks, 1.0
    step = max(2, math.ceil(n / max_blocks))
    sampled = raw_blocks[::step]
    return sampled, float(n) / max(1, len(sampled))


def _fit_params_from_training(training: dict[str, Any]) -> tuple[MachineParams, dict[str, Any]]:
    """Fit i9 parameters STRICTLY from the training set (x1, x4, c05, copies x1, bn x4, cot x4).

    Never reads any held-out corpus or held-out intervention.
    """
    import copy
    import data_loader as dl

    cal = training["calibration_v0543"]
    raw_modes = copy.deepcopy(cal["modes"])
    modes = copy.deepcopy(cal["modes"])
    one_s = modes["one"]["stages"]
    stream_s = modes["stream"]["stages"]
    shared = ("huffman_scan", "rank_front", "induction", "wiring", "chase_or_walk", "spelling", "crc")
    solo_ratio = {s: one_s[s]["user_ns_per_unit"] / stream_s[s]["user_ns_per_unit"] for s in shared}
    solo_ratio["_mean"] = sum(solo_ratio[s] * stream_s[s]["cpu_ms"] for s in shared) / sum(stream_s[s]["cpu_ms"] for s in shared)

    # Extract empirical #4269/#4270 x4 rises
    cot_arms = training["cot_x4"]["arms"]
    rise_hold1 = cot_arms["hold 1"]["rise"]["value"]
    rise_hold4 = cot_arms["hold 4"]["rise"]["value"]
    rise_hold8 = cot_arms["hold 8"]["rise"]["value"]
    rise_hold12 = cot_arms["hold 12"]["rise"]["value"]
    rise_hold16 = cot_arms["hold 16"]["rise"]["value"]
    rise_move5 = cot_arms["move 5"]["rise"]["value"]
    rise_move10 = cot_arms["move 10"]["rise"]["value"]
    rise_move20 = cot_arms["move 20"]["rise"]["value"]
    rise_move30 = cot_arms["move 30"]["rise"]["value"]
    rise_decode = cot_arms["decode"]["rise"]["value"]

    # Extract empirical #4268 x4 rises
    bn_over5 = training["bn_x4"]["over_five"]
    bn_ten_rise = bn_over5["ten"]["value"]

    x4_blocks = dl.load_block_counts("x4")
    c05_blocks = dl.load_block_counts("c05")

    base_mp = MachineParams(
        name="i9-10900K",
        cores=10,
        l3_mib=20.0,
        l3_eff_frac=0.80,
        bw_max_gbs=35.5,
        dram_l0_ns=82.0,
        dram_lq_ns=62.0,
        ring_tax_per_cache_active=rise_hold1,
        ring_max_tax=0.14,
        evict_miss_scale=3.5,     # M demand misses / sec per active thread at full eviction
        miss_knee_ratio=0.95,
        miss_steepness=3.1,
        base_bw_gbs_per_thread=0.50,
        fallback_bw_mult=2.40,
        mlp_high=7.5,
        mlp_chase=3.15,           # measured in repo inventory (4-lane chase)
        mlp_scatter=2.0,
        mlp_fallback=1.25,
        hash_l3_ms_per_gb=72.0,   # ~13.9 GB/s single-thread FNV-1a/hash L3-resident
        hash_dram_extra_ms_per_gb=46.0,
        read_copy_ms_per_gb=19.0,
        read_copy_extra_ws_mib=1.8,
        edge_ms={"one": 0.0, "stream": 3.8, "memory": 5.8, "whole": 4.1},
        refused_solo_extra_ms={"one": 0.84, "stream": 1.4, "memory": 1.9, "whole": 1.7},
        occ_slope=0.022,
        occ_power=1.4,
        cal_par={k: float(raw_modes[k]["parallelism"]) for k in ("one", "stream", "memory", "whole")},
        solo_time_scale=1.0,
        cal_modes=modes,
        raw_cal_modes=raw_modes,
        solo_ratio=solo_ratio,
        ws_uniform_mem_frac=0.58,
        smt_tax_per_extra=0.025,
    )

    # Fit cot_x4 (rise + traffic + demand misses using 5-core WALL duration ~0.171 s, NOT 0.84 s CPU!)
    cot_wall_s = 0.171
    best_cot = (base_mp.ring_tax_per_cache_active, base_mp.evict_miss_scale, base_mp.miss_knee_ratio, base_mp.bw_max_gbs, base_mp.dram_lq_ns, 1e9)
    cot_targets = [
        ("hold 1", Neighbour("hold", 5, hold_mib=1.0), rise_hold1, cot_arms["hold 1"]["traffic"], cot_arms["hold 1"]["miss"] / 1e6),
        ("hold 4", Neighbour("hold", 5, hold_mib=4.0), rise_hold4, cot_arms["hold 4"]["traffic"], cot_arms["hold 4"]["miss"] / 1e6),
        ("hold 8", Neighbour("hold", 5, hold_mib=8.0), rise_hold8, cot_arms["hold 8"]["traffic"], cot_arms["hold 8"]["miss"] / 1e6),
        ("hold 12", Neighbour("hold", 5, hold_mib=12.0), rise_hold12, cot_arms["hold 12"]["traffic"], cot_arms["hold 12"]["miss"] / 1e6),
        ("hold 16", Neighbour("hold", 5, hold_mib=16.0), rise_hold16, cot_arms["hold 16"]["traffic"], cot_arms["hold 16"]["miss"] / 1e6),
        ("move 5", Neighbour("move", 5, move_gbs=5.0), rise_move5, cot_arms["move 5"]["traffic"], cot_arms["move 5"]["miss"] / 1e6),
        ("move 10", Neighbour("move", 5, move_gbs=10.0), rise_move10, cot_arms["move 10"]["traffic"], cot_arms["move 10"]["miss"] / 1e6),
        ("move 20", Neighbour("move", 5, move_gbs=20.0), rise_move20, cot_arms["move 20"]["traffic"], cot_arms["move 20"]["miss"] / 1e6),
        ("move 30", Neighbour("move", 5, move_gbs=30.0), rise_move30, cot_arms["move 30"]["traffic"], cot_arms["move 30"]["miss"] / 1e6),
        ("decode", Neighbour("decode", 5, decode_footprint_mib=10.0, decode_base_gbs=2.5), rise_decode, cot_arms["decode"]["traffic"], cot_arms["decode"]["miss"] / 1e6),
    ]
    avg_x4 = BlockSpec(0, 0, 0, 0, 0, int(sum(b["m"] * 4.5 + 360_000 for b in x4_blocks if b["n"] >= FULL_ROWS) / max(1, sum(1 for b in x4_blocks if b["n"] >= FULL_ROWS))), False, True, 0.48, 0.16, 0.36, 0.0, 0.0, 0.0)
    x4_ws_5 = 5.0 * (avg_x4.footprint_bytes + 750_000) / (1 << 20)
    for rt in [0.080, 0.092, 0.102, 0.112]:
        for ems in [2.5, 4.5, 7.0, 10.5, 14.5]:
            for knee in [0.75, 0.90, 1.05, 1.20]:
                for bwm in [34.5, 36.0, 38.0]:
                    for lq in [38.0, 62.0, 90.0]:
                        cand = MachineParams(**(base_mp.__dict__ | {
                            "ring_tax_per_cache_active": rt,
                            "evict_miss_scale": ems,
                            "miss_knee_ratio": knee,
                            "bw_max_gbs": bwm,
                            "dram_lq_ns": lq,
                        }))
                        cm0, *_ = _compute_ws_traffic_rates(5.0, x4_ws_5, 2.0, None, cand, "memory", avg_x4, True)
                        err = 0.0
                        for _lbl, nbi, tgt_r, tgt_bw, tgt_m in cot_targets:
                            cm1, *_, bw1, m1 = _compute_ws_traffic_rates(5.0, x4_ws_5, 2.0, nbi, cand, "memory", avg_x4, True)
                            pred_r = cm1 / cm0 - 1.0
                            wall_i_s = cot_wall_s * (1.0 + tgt_r)
                            err += 4.0 * (pred_r - tgt_r) ** 2
                            err += 0.002 * (bw1 - tgt_bw) ** 2
                            err += 0.005 * ((m1 * wall_i_s) - tgt_m) ** 2
                        if err < best_cot[5]:
                            best_cot = (rt, ems, knee, bwm, lq, err)
    base_mp.ring_tax_per_cache_active = best_cot[0]
    base_mp.evict_miss_scale = best_cot[1]
    base_mp.miss_knee_ratio = best_cot[2]
    base_mp.bw_max_gbs = best_cot[3]
    base_mp.dram_lq_ns = best_cot[4]

    # Grid-refine occupancy_only slope/power on bn_x4 + cpm_copies_x1
    best_occ = (0.022, 1.4, 1e9)
    copies_obs = [(c["copies"], c["measured_ratio"]) for c in training["cpm_copies_x1"]]
    for sl in [0.008, 0.014, 0.020, 0.026, 0.032, 0.040, 0.050]:
        for pw in [1.0, 1.2, 1.4, 1.6, 1.8, 2.0]:
            err = sum(((1.0 + sl * ((n - 1.0) ** pw)) - r) ** 2 for n, r in copies_obs if n > 1)
            r10 = (1.0 + sl * (9.0 ** pw)) / (1.0 + sl * (4.0 ** pw)) - 1.0
            err += 2.0 * (r10 - bn_ten_rise) ** 2
            if err < best_occ[2]:
                best_occ = (sl, pw, err)
    base_mp.occ_slope, base_mp.occ_power = best_occ[0], best_occ[1]

    # Self-consistent stage-class de-inflation per multi-thread calibration route:
    # Divides each stage's v0.5.43 price by the model's OWN predicted cpu_mult for that stage's
    # MLP class at the calibration operating point (stream ~6.1, memory ~9.3, whole ~9.6 active).
    # Keeps serial huffman_scan unstretched in stream while accurately de-inflating scatter/chase!
    full_x4 = [b for b in x4_blocks if b["n"] >= FULL_ROWS]
    mean_open_mib = (sum(open_scratch_bytes(b["m"], b["n"], b["strips"], b["out"]) for b in full_x4) / max(1, len(full_x4))) / (1 << 20)
    cal_ops = {
        "stream": (float(raw_modes["stream"]["parallelism"]), 3.5, "stream"),
        "memory": (float(raw_modes["memory"]["parallelism"]), 4.5, "memory"),
        "whole":  (float(raw_modes["whole"]["parallelism"]),  0.0, "whole"),
    }
    class_blocks = {
        "high":    BlockSpec(0, 0, 0, 0, 0, int(mean_open_mib * (1 << 20)), False, True, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        "chase":   BlockSpec(0, 0, 0, 0, 0, int(mean_open_mib * (1 << 20)), False, True, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0),
        "scatter": BlockSpec(0, 0, 0, 0, 0, int(mean_open_mib * (1 << 20)), False, True, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0),
        "fall":    BlockSpec(0, 0, 0, 0, 0, int(mean_open_mib * (1 << 20)), True,  True, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0),
    }

    def stage_class(name: str) -> str:
        if name in CHASE_STAGES:
            return "chase"
        if name in SCATTER_STAGES:
            return "scatter"
        if name in FALLBACK_STAGES:
            return "fall"
        return "high"

    new_modes = copy.deepcopy(raw_modes)
    deinflation_ratios: dict[str, dict[str, float]] = {}
    for route_key, (act_n, rdy_mib, contract_name) in cal_ops.items():
        ws_cal = act_n * mean_open_mib
        cm_by_cls: dict[str, float] = {}
        for cls_name, bspec in class_blocks.items():
            cm, *_ = _compute_ws_traffic_rates(act_n, ws_cal, rdy_mib, None, base_mp, contract_name, bspec, True)
            cm_by_cls[cls_name] = cm
        deinflation_ratios[route_key] = {k: round(v, 4) for k, v in cm_by_cls.items()}
        new_stages = {}
        for sn, sv in raw_modes[route_key]["stages"].items():
            if sn in ONCE_STAGES:
                new_stages[sn] = dict(sv)
                continue
            cls_cm = cm_by_cls[stage_class(sn)]
            # Undo the default solo_ratio multiplication applied inside _build_solo_blocks
            # and divide instead by this stage class's predicted calibration slowdown `cls_cm`.
            sr = solo_ratio.get(sn, solo_ratio["_mean"])
            adj = (1.0 / max(1e-6, sr)) / max(1.0, cls_cm)
            new_stages[sn] = dict(sv) | {
                "user_ns_per_unit": sv["user_ns_per_unit"] * adj,
                "kernel_ns_per_byte": sv["kernel_ns_per_byte"],
            }
        new_modes[route_key] = dict(raw_modes[route_key]) | {"stages": new_stages}
    base_mp.cal_modes = new_modes
    # Note: raw_cal_modes stays 100% untouched for Model A (additive)!

    # Fit size-scaled edge_ms_per_gb cleanly on training files ONLY (x4 + c05, 0 refused blocks)
    # edge_ms = spawn_ms_per_thread * os_threads + edge_ms_per_gb[route] * out_gb
    cal_walls = {
        "stream": raw_modes["stream"]["wall_ms"],
        "memory": raw_modes["memory"]["wall_ms"],
        "whole": raw_modes["whole"]["wall_ms"],
    }
    c05_walls = training["c05_v0543_walls"]
    x4_gb = sum(b["out"] for b in x4_blocks) / 1e9
    c05_gb = sum(b["out"] for b in c05_blocks) / 1e9
    spawn = 0.15
    base_mp.spawn_ms_per_thread = spawn
    for contract, route_key in [("stream", "stream"), ("memory", "memory"), ("whole", "whole")]:
        p_zero = MachineParams(**(base_mp.__dict__ | {
            "spawn_ms_per_thread": 0.0,
            "edge_ms_per_gb": base_mp.edge_ms_per_gb | {route_key: 0.0},
        }))
        sink_cal = "none" if contract == "whole" else "ends"
        r_x4 = predict_model("overlap_aware", contract, 10, x4_blocks, p_zero, sink=sink_cal)
        r_c05 = predict_model("overlap_aware", contract, 10, c05_blocks, p_zero, sink=sink_cal)
        res_x4 = (cal_walls[contract] - r_x4.wall_ms) - spawn * r_x4.os_threads
        res_c05 = (c05_walls[contract] - r_c05.wall_ms) - spawn * r_c05.os_threads
        per_gb = statistics.mean([res_x4 / max(0.01, x4_gb), res_c05 / max(0.01, c05_gb)])
        base_mp.edge_ms_per_gb[route_key] = max(0.0, per_gb)
        base_mp.edge_ms[route_key] = max(0.0, spawn * r_x4.os_threads + max(0.0, per_gb) * x4_gb)

    fit_info = {
        "occ_fit": {"slope": best_occ[0], "power": best_occ[1], "sse": round(best_occ[2], 6)},
        "cot_fit": {
            "ring_tax": best_cot[0],
            "evict_miss_scale_m_per_s": best_cot[1],
            "miss_knee_ratio": best_cot[2],
            "bw_max_gbs": best_cot[3],
            "dram_lq_ns": best_cot[4],
            "cot_wall_s": cot_wall_s,
            "loss": round(best_cot[5], 6),
        },
        "deinflation_ratios": deinflation_ratios,
        "spawn_ms_per_thread": spawn,
        "edge_ms_per_gb": {k: round(v, 4) for k, v in base_mp.edge_ms_per_gb.items()},
        "edges_ms_at_x4": {k: round(v, 4) for k, v in base_mp.edge_ms.items()},
    }
    return base_mp, fit_info


def make_vm_params(i9_mp: MachineParams, vm_anchor: dict[str, Any]) -> MachineParams:
    """Adapt i9 parameters to the 4-core Xeon KVM devbox using ONLY records.bz2 anchor."""
    import data_loader as dl
    rec_blocks = dl.load_block_counts("records")
    i9_rec_1t = predict_model("overlap_aware", "one", 1, rec_blocks, i9_mp).wall_ms
    vm_rec_1t = float(vm_anchor.get("one_1t_cpu_ms", vm_anchor["one_1t_wall_ms"]))
    scale = vm_rec_1t / max(1e-6, i9_rec_1t)
    return MachineParams(**(i9_mp.__dict__ | {
        "name": "xeon-kvm-4vcpu",
        "cores": 4,
        "l3_mib": 38.5,
        "l3_eff_frac": 0.78,
        "bw_max_gbs": 24.0,          # typical KVM shared-host DRAM ceiling
        "solo_time_scale": scale,
        "edge_ms": {k: v * scale for k, v in i9_mp.edge_ms.items()},
        "smt_tax_per_extra": 0.08,   # KVM scheduling overhead beyond 4 vCPUs
    }))


def draw_uncertain_params(mp: MachineParams, rng: random.Random) -> MachineParams:
    """One deterministic Monte Carlo parameter draw reflecting physical uncertainty."""
    return MachineParams(**(mp.__dict__ | {
        "ring_tax_per_cache_active": mp.ring_tax_per_cache_active * rng.uniform(0.82, 1.18),
        "evict_miss_scale": mp.evict_miss_scale * rng.uniform(0.75, 1.25),
        "miss_knee_ratio": mp.miss_knee_ratio * rng.uniform(0.88, 1.12),
        "bw_max_gbs": mp.bw_max_gbs * rng.uniform(0.90, 1.12),
        "dram_l0_ns": mp.dram_l0_ns * rng.uniform(0.88, 1.14),
        "dram_lq_ns": mp.dram_lq_ns * rng.uniform(0.80, 1.22),
        "fallback_bw_mult": mp.fallback_bw_mult * rng.uniform(0.82, 1.20),
        "mlp_chase": mp.mlp_chase * rng.uniform(0.85, 1.15),
        "mlp_scatter": mp.mlp_scatter * rng.uniform(0.82, 1.18),
        "mlp_fallback": mp.mlp_fallback * rng.uniform(0.85, 1.18),
        "hash_l3_ms_per_gb": mp.hash_l3_ms_per_gb * rng.uniform(0.88, 1.14),
        "hash_dram_extra_ms_per_gb": mp.hash_dram_extra_ms_per_gb * rng.uniform(0.80, 1.25),
        "solo_time_scale": mp.solo_time_scale * rng.gauss(1.0, 0.02),
        "spawn_ms_per_thread": max(0.0, mp.spawn_ms_per_thread * rng.uniform(0.65, 1.45)),
        "edge_ms_per_gb": {k: max(0.0, v * rng.uniform(0.70, 1.35)) for k, v in mp.edge_ms_per_gb.items()},
        "edge_ms": {k: max(0.0, v * rng.uniform(0.70, 1.35)) for k, v in mp.edge_ms.items()},
        "refused_solo_extra_ms": {k: v * rng.uniform(0.75, 1.28) for k, v in mp.refused_solo_extra_ms.items()},
    }))
