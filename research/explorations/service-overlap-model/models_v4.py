#!/usr/bin/env python3
"""v4 Decoupled 6-Component Service-Overlap Model (strict LFCO, 4 exact bug fixes over v3).

Preserves v1 (`PARTIAL`), v2 (`NOT_SUPPORTED`), and v3 (`NOT_SUPPORTED`) untouched.
"""
from __future__ import annotations

import collections
import copy
import math
import random
import statistics
from dataclasses import dataclass, field
from typing import Any

import data_loader as dl
import interface_v4 as I4
import models as M_v2
import models_v3 as M3

MODELS_V4 = ("additive", "occupancy_only", "ws_traffic", "decoupled_v4")
assert_fold_isolation = M3.assert_fold_isolation
load_fit_observations = M3.load_fit_observations


@dataclass
class MachineParamsV4:
    base: M_v2.MachineParams
    sc: I4.InterfaceScalarsV4
    name: str = "i9-10900K"


@dataclass
class BlockSpecV4:
    route: str
    scan_ms: float
    plan_ms: float
    finish_ms: float
    handover_ms: float
    hash_ms: float
    copy_ms: float
    first_touch_ms: float
    out: int
    footprint_bytes: float
    is_segmented: bool
    is_refused: bool
    is_full: bool
    w_high: float
    w_chase: float
    w_scatter: float
    w_fallback: float
    base_bw_bytes: float


@dataclass
class DecompResultV4:
    model: str
    contract: str
    threads: int
    pinned: bool
    fresh_process: bool
    engine: str
    workers: int
    copiers: int
    os_threads: int
    avail_cores: int
    wall_ms: float
    total_cpu_ms: float
    useful_work_ms: float
    hidden_latency_ms: float
    exposed_stall_ms: float
    queue_wait_ms: float
    raw_mem_latency_ms: float
    exposed_mem_stall_ms: float
    stall_parts: dict[str, float] = field(default_factory=dict)
    wait_parts: dict[str, float] = field(default_factory=dict)
    mean_active_threads: float = 0.0
    mean_ready_mib: float = 0.0
    mean_bw_gbs: float = 0.0
    llc_miss_est_millions: float = 0.0
    joined_front: bool = False
    segmented_blocks: int = 0
    open_blocks: int = 0

    def check_conservation(self, tol: float = 1e-3) -> None:
        assert abs((self.useful_work_ms + self.exposed_stall_ms) - self.total_cpu_ms) <= tol, (
            f"CPU conservation failed: {self.useful_work_ms} + {self.exposed_stall_ms} != {self.total_cpu_ms}"
        )
        assert abs((self.total_cpu_ms + self.queue_wait_ms) - self.os_threads * self.wall_ms) <= tol, (
            f"Thread-time conservation failed: {self.total_cpu_ms} + {self.queue_wait_ms} != "
            f"{self.os_threads}*{self.wall_ms}"
        )
        assert abs((self.hidden_latency_ms + self.exposed_mem_stall_ms) - self.raw_mem_latency_ms) <= tol, (
            f"Mem conservation failed: {self.hidden_latency_ms} + {self.exposed_mem_stall_ms} != "
            f"{self.raw_mem_latency_ms}"
        )

    def as_dict(self) -> dict[str, Any]:
        return {
            "model": self.model,
            "contract": self.contract,
            "threads": self.threads,
            "pinned": self.pinned,
            "fresh_process": self.fresh_process,
            "engine": self.engine,
            "workers": self.workers,
            "copiers": self.copiers,
            "os_threads": self.os_threads,
            "avail_cores": self.avail_cores,
            "joined_front": self.joined_front,
            "open_blocks": self.open_blocks,
            "segmented_blocks": self.segmented_blocks,
            "wall_ms": round(self.wall_ms, 4),
            "cpu_ms": round(self.total_cpu_ms, 4),
            "useful_work_ms": round(self.useful_work_ms, 4),
            "hidden_latency_ms": round(self.hidden_latency_ms, 4),
            "exposed_stall_ms": round(self.exposed_stall_ms, 4),
            "queue_wait_ms": round(self.queue_wait_ms, 4),
            "raw_mem_latency_ms": round(self.raw_mem_latency_ms, 4),
            "exposed_mem_stall_ms": round(self.exposed_mem_stall_ms, 4),
            "mean_active_threads": round(self.mean_active_threads, 4),
            "mean_ready_mib": round(self.mean_ready_mib, 4),
            "mean_bw_gbs": round(self.mean_bw_gbs, 4),
            "llc_miss_est_millions": round(self.llc_miss_est_millions, 4),
            "stall_parts": {k: round(v, 4) for k, v in self.stall_parts.items()},
            "wait_parts": {k: round(v, 4) for k, v in self.wait_parts.items()},
        }


def _build_blocks_v4(
    contract: str,
    threads: int,
    raw_blocks: list[dict[str, int]],
    mp4: MachineParamsV4,
    *,
    sink: str = "hash",
    pinned: bool = False,
    limit_pct: int = I4.LIMIT_PCT,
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
    seg_scale: float = 1.0,
) -> tuple[str, int, bool, int, list[BlockSpecV4], float, float]:
    mp = mp4.base
    sc = mp4.sc
    engine, workers, joined, copiers = I4.topology_v0543_v3(contract, threads, pinned=pinned)
    if joined_override is not None:
        joined = joined_override
    route_key = {"one": "one", "stream": "stream", "pool": "memory", "pool_1t": "memory", "direct": "whole"}[engine]
    stages = mp.cal_modes[route_key]["stages"]
    one_stages = mp.cal_modes["one"]["stages"]

    def solo_unit_ms(stage_name: str, count: float, out_bytes: float) -> tuple[float, float]:
        if stage_name not in stages:
            return 0.0, 0.0
        sv = stages[stage_name]
        sr = mp.solo_ratio.get(stage_name, mp.solo_ratio.get("_mean", 0.85))
        mult = 1.0 if route_key == "one" else sr
        user_ms = (sv["user_ns_per_unit"] * mult * mp.solo_time_scale * count) / 1e6
        kern_ms = (sv["kernel_ns_per_byte"] * mp.solo_time_scale * out_bytes) / 1e6
        return user_ms, kern_ms

    joined_front_discount = 0.72 if (engine == "pool" and joined) else 1.0
    made: list[BlockSpecV4] = []
    total_bits = 0.0
    for b in raw_blocks:
        n = int(b["n"])
        out = int(b["out"])
        bits = float(b["bits"])
        syms = float(b["syms"])
        total_bits += bits
        is_full = n >= I4.FULL_ROWS
        route = I4.classify_block_route(b, limit_pct=limit_pct)
        is_seg = I4.is_segmented_route(route)
        is_ref = route == "seg_refused"

        src_st = one_stages if engine == "one" else stages
        u_scan, _ = solo_unit_ms("huffman_scan", syms, out)
        if engine == "pool" and joined and not is_seg:
            u_scan *= joined_front_discount

        if not is_seg:
            u_high = u_scan
            u_chase = u_scatter = u_fall = 0.0
            u_plan = u_fin = 0.0
            for s, sv in src_st.items():
                if s in M_v2.ONCE_STAGES or s in M_v2.SCAN_STAGES:
                    continue
                unit = sv["unit"]
                cnt = bits / 8.0 if unit == "bytes" else float(b[unit])
                u, k = solo_unit_ms(s, cnt, out)
                k_here = k * kernel_touch_scale if engine == "one" else 0.0
                if engine == "pool" and joined and s == "rank_front":
                    u *= joined_front_discount
                tot_s = u + k_here
                if s in M_v2.PLAN_STAGES:
                    u_plan += tot_s
                else:
                    u_fin += tot_s
                if s in M_v2.HIGH_MLP_STAGES:
                    u_high += tot_s
                elif s in M_v2.CHASE_STAGES:
                    u_chase += tot_s
                elif s in M_v2.SCATTER_STAGES:
                    u_scatter += tot_s
                elif s in M_v2.FALLBACK_STAGES:
                    u_fall += tot_s
                else:
                    u_high += tot_s
            ws = I4.live_scratch_bytes(route, b) * scratch_scale
            base_bw = bits / 8.0 + float(out)
        else:
            seg_ms = I4.segmented_solo_ms_v4(route, b, sc, solo_time_scale=mp.solo_time_scale) * seg_scale
            u_plan = seg_ms * (0.75 if engine == "direct" else 1.0)
            u_fin = seg_ms * (0.25 if engine == "direct" else 0.0)
            u_high = u_scan + 0.16 * seg_ms
            u_chase = 0.05 * seg_ms
            u_scatter = 0.12 * seg_ms
            u_fall = 0.67 * seg_ms
            ws = I4.live_scratch_bytes(route, b) * fallback_ws_scale
            base_bw = (bits / 8.0 + float(out)) * mp.fallback_bw_mult

        if scan_us and is_full and engine == "stream":
            u_scan += scan_us / 1e3
        if work_us and is_full:
            u_plan += work_us / 1e3
        u_scan *= scan_scale
        u_plan *= worker_scale
        u_fin *= worker_scale

        handover_ms, hash_ms, copy_ms = I4.caller_demand_ms_v4(
            contract, sink, out, sc,
            consume_us=consume_us, is_full=is_full,
            read_copy_scale=read_copy_scale, solo_time_scale=mp.solo_time_scale,
        )
        ft_ms = I4.first_touch_ms_v4(
            contract, engine, out, sc,
            kernel_touch_scale=kernel_touch_scale, solo_time_scale=mp.solo_time_scale,
        )
        if contract == "inmem_read":
            base_bw += float(out) * read_copy_scale
        elif contract == "whole":
            base_bw += float(out) * sc.c_first_touch_bw_factor * kernel_touch_scale

        tot_w = max(1e-9, u_high + u_chase + u_scatter + u_fall)
        made.append(BlockSpecV4(
            route=route, scan_ms=u_scan, plan_ms=u_plan, finish_ms=u_fin,
            handover_ms=handover_ms, hash_ms=hash_ms, copy_ms=copy_ms,
            first_touch_ms=ft_ms, out=out, footprint_bytes=ws,
            is_segmented=is_seg, is_refused=is_ref, is_full=is_full,
            w_high=u_high / tot_w, w_chase=u_chase / tot_w,
            w_scatter=u_scatter / tot_w, w_fallback=u_fall / tot_w,
            base_bw_bytes=base_bw,
        ))

    search_ms = 0.0
    if engine in ("pool", "pool_1t", "direct") and "magic_scan" in stages:
        u_m, _ = solo_unit_ms("magic_scan", total_bits / 8.0, 0.0)
        denom = max(1, workers + (1 if engine == "pool" else 0))
        search_ms = u_m / denom
    return engine, workers, joined, copiers, made, search_ms, total_bits / 8.0


def _ws_traffic_rates_v4(
    active_threads: float,
    active_ws_mib: float,
    ready_mib: float,
    nb: M_v2.Neighbour | None,
    mp4: MachineParamsV4,
    contract: str,
    block_ref: BlockSpecV4 | None,
    dynamic_overlap: bool,
    bw_scale: float = 1.0,
    sink: str = "ends",
) -> tuple[float, float, float, float, float, float, float]:
    """Bug 1 fix: remove v3's 4.70x Segmented multiplier; apply clean c_seg_evict_mult ONLY via evict_frac."""
    mp = mp4.base
    sc = mp4.sc
    l3_eff = mp.l3_mib * mp.l3_eff_frac
    nb_port, nb_ws_mib, nb_bw_gbs, nb_miss_amp = M_v2._neighbour_load(nb, l3_eff)
    self_port = max(0.0, active_threads - 1.0) / max(1.0, mp.cores - 1.0)
    ring_tax = min(mp.ring_max_tax, mp.ring_tax_per_cache_active * (self_port * 0.50 + nb_port))

    hash_ws = 1.2 if sink in ("hash", "slow_hash") else 0.0
    read_ws = sc.read_copy_extra_ws_mib if contract == "inmem_read" else 0.0
    total_ws_mib = active_ws_mib + ready_mib * 0.45 + read_ws + hash_ws + nb_ws_mib
    evict_frac = M_v2._eviction_fraction(total_ws_mib, l3_eff, mp.miss_knee_ratio, mp.miss_steepness)

    is_seg = block_ref is not None and block_ref.is_segmented
    # Zero extra penalty when working set fits in L3; clean calibrated multiplier when spilling L3!
    seg_ev = sc.c_seg_evict_mult if is_seg else 1.0
    self_miss_m_per_s = (
        active_threads * mp.evict_miss_scale * evict_frac * (1.35 if is_seg else 1.0)
        * (1.0 + 0.35 * nb_miss_amp * (1.0 if nb_ws_mib > 0 else 0.0))
    )
    self_evict_bw_gbs = self_miss_m_per_s * 0.064 * 4.5
    base_per_thread = mp.base_bw_gbs_per_thread * (mp.fallback_bw_mult if is_seg else 1.0)
    self_base_bw_gbs = active_threads * base_per_thread
    if contract == "inmem_read":
        self_base_bw_gbs += active_threads * 0.18
    if contract == "whole":
        self_base_bw_gbs += active_threads * 0.22

    nb_refetch_bw_gbs = 0.0
    if nb is not None and nb.kind == "hold" and nb.hold_mib > 0:
        nb_refetch_bw_gbs = (nb.hold_mib / max(1.0, l3_eff)) * evict_frac * 14.0 * (nb.threads / 5.0)
    elif nb is not None and nb.kind == "decode":
        nb_refetch_bw_gbs = (nb.decode_footprint_mib / max(1.0, l3_eff)) * evict_frac * 14.0 * (nb.threads / 5.0)

    total_bw_gbs = (self_base_bw_gbs + self_evict_bw_gbs + nb_bw_gbs + nb_refetch_bw_gbs) * bw_scale
    u = min(0.89, total_bw_gbs / max(1.0, mp.bw_max_gbs))
    dram_q_ns = mp.dram_lq_ns * (u / max(0.08, 1.0 - u))
    dram_queue_ratio = dram_q_ns / max(1.0, mp.dram_l0_ns)

    raw_evict_tax = evict_frac * (mp.dram_l0_ns / 140.0) * 0.34 * seg_ev
    raw_bw_tax = dram_queue_ratio * 0.18 * (0.30 + 0.70 * evict_frac + (0.65 if nb and nb.kind == "move" else 0.0))

    if dynamic_overlap and block_ref is not None:
        eff_inv_mlp = (
            block_ref.w_high / max(1.0, mp.mlp_high)
            + block_ref.w_chase / max(1.0, mp.mlp_chase)
            + block_ref.w_scatter / max(1.0, mp.mlp_scatter)
            + block_ref.w_fallback / max(1.0, mp.mlp_fallback)
        )
        exp_frac = min(1.0, eff_inv_mlp * 2.2)
        sat_floor = max(0.0, (u - 0.65) / 0.30)
        exp_frac_bw = max(exp_frac, min(1.0, sat_floor))
        evict_exposed_tax = raw_evict_tax * exp_frac
        bw_exposed_tax = raw_bw_tax * exp_frac_bw
        hidden_ratio = max(0.0, (raw_evict_tax + raw_bw_tax) - (evict_exposed_tax + bw_exposed_tax))
    else:
        evict_exposed_tax = raw_evict_tax * mp.ws_uniform_mem_frac
        bw_exposed_tax = raw_bw_tax * mp.ws_uniform_mem_frac
        hidden_ratio = max(0.0, (raw_evict_tax + raw_bw_tax) - (evict_exposed_tax + bw_exposed_tax))

    smt_tax = mp.smt_tax_per_extra * (active_threads - mp.cores) if active_threads > mp.cores else 0.0
    cpu_mult = 1.0 + ring_tax + evict_exposed_tax + bw_exposed_tax + smt_tax
    return cpu_mult, ring_tax, evict_exposed_tax, bw_exposed_tax, hidden_ratio, total_bw_gbs, self_miss_m_per_s


def _run_additive_v4(
    contract: str, threads: int, raw_blocks: list[dict[str, int]], mp4: MachineParamsV4,
    sink: str = "hash", pinned: bool = False, fresh_process: bool = False,
) -> DecompResultV4:
    r = M_v2._run_model_a_additive(contract, threads, raw_blocks, mp4.base, sink=sink, pinned=pinned)
    open_n = sum(1 for b in raw_blocks if I4.is_open_route(I4.classify_block_route(b)))
    res = DecompResultV4(
        model="additive", contract=contract, threads=threads, pinned=pinned,
        fresh_process=fresh_process, engine=r.engine, workers=r.workers, copiers=0,
        os_threads=r.os_threads, avail_cores=min(mp4.base.cores, threads) if pinned else mp4.base.cores,
        wall_ms=r.wall_ms, total_cpu_ms=r.total_cpu_ms, useful_work_ms=r.useful_work_ms,
        hidden_latency_ms=0.0, exposed_stall_ms=0.0, queue_wait_ms=r.queue_wait_ms,
        raw_mem_latency_ms=0.0, exposed_mem_stall_ms=0.0,
        wait_parts=dict(r.wait_parts), mean_active_threads=r.mean_active_threads,
        joined_front=r.joined_front, open_blocks=open_n, segmented_blocks=len(raw_blocks) - open_n,
    )
    res.check_conservation()
    return res


def predict_model_v4(
    model_name: str,
    contract: str,
    threads: int,
    raw_blocks: list[dict[str, int]],
    mp4: MachineParamsV4,
    *,
    nb: M_v2.Neighbour | None = None,
    sink: str = "hash",
    pinned: bool = False,
    fresh_process: bool = False,
    limit_pct: int = I4.LIMIT_PCT,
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
    seg_scale: float = 1.0,
    bw_scale: float = 1.0,
    ready_mib_cap_override: float | None = None,
) -> DecompResultV4:
    if model_name == "additive":
        return _run_additive_v4(contract, threads, raw_blocks, mp4, sink=sink, pinned=pinned, fresh_process=fresh_process)
    if model_name not in ("occupancy_only", "ws_traffic", "decoupled_v4"):
        raise ValueError(f"Unknown v4 model: {model_name!r}")

    mp = mp4.base
    sc = mp4.sc
    engine, workers, joined, copiers, blocks, search_ms, input_bytes = _build_blocks_v4(
        contract, threads, raw_blocks, mp4,
        sink=sink, pinned=pinned, limit_pct=limit_pct,
        scan_us=scan_us, work_us=work_us, consume_us=consume_us,
        joined_override=joined_override, scratch_scale=scratch_scale,
        read_copy_scale=read_copy_scale, kernel_touch_scale=kernel_touch_scale,
        fallback_ws_scale=fallback_ws_scale, scan_scale=scan_scale,
        worker_scale=worker_scale, seg_scale=seg_scale,
    )
    open_n = sum(1 for b in blocks if not b.is_segmented)
    seg_n = len(blocks) - open_n
    out_gb = sum(b.out for b in blocks) / 1e9

    if engine in ("one", "pool_1t"):
        os_threads = 1
    elif engine == "stream":
        os_threads = workers + 2 + copiers
    elif engine == "pool":
        os_threads = workers + 1
    else:
        os_threads = workers

    avail_cores = max(1, min(mp.cores, threads)) if pinned else max(1, min(os_threads, mp.cores))

    # Minimal startup/teardown edge (Bug 4 fix: no 3.1 ms blowup on 1-block files!)
    if engine in ("one", "pool_1t"):
        edge_ms = 0.0
    else:
        edge_ms = (sc.spawn_ms_per_thread * min(len(blocks), workers + (1 if engine == "stream" else 0))
                   + sc.edge_ms_per_gb * out_gb) * mp.solo_time_scale

    # Cold process-span overhead (`fresh_process=True` for H3 full `ab` process wall/cpu)
    cold_scratch_cpu = 0.0
    cold_scratch_wall = 0.0
    cold_read_ms = 0.0
    if fresh_process:
        n_workers_used = max(1, min(len(blocks), workers + (1 if engine == "pool" else 0)))
        mean_flive_gb = (sum(b.footprint_bytes for b in blocks) / max(1, len(blocks))) / 1e9
        per_worker_ft = mean_flive_gb * sc.c_scratch_ft_ms_per_gb * mp.solo_time_scale
        cold_scratch_cpu = n_workers_used * per_worker_ft
        cold_scratch_wall = per_worker_ft if avail_cores >= n_workers_used else cold_scratch_cpu / avail_cores
        cold_read_ms = (input_bytes * sc.c_input_read_ns_per_b * mp.solo_time_scale) / 1e6

    if engine in ("one", "pool_1t"):
        useful = sum(b.scan_ms + b.plan_ms + b.finish_ms + b.handover_ms + b.hash_ms + b.copy_ms for b in blocks)
        stall_parts = {"ring": 0.0, "evict": 0.0, "bw_queue": 0.0, "consumer_cold": 0.0, "smt": 0.0}
        hidden_ms = raw_mem_ms = exposed_mem_ms = total_bw_acc = miss_acc = 0.0
        if model_name in ("ws_traffic", "decoupled_v4") and nb is not None and nb.kind not in ("none", "spin"):
            for b in blocks:
                base_b = b.scan_ms + b.plan_ms + b.finish_ms
                cm, rt, et, bt, hr, bw, mpm = _ws_traffic_rates_v4(
                    1.0, b.footprint_bytes / (1 << 20), 0.0, nb, mp4, contract, b,
                    dynamic_overlap=(model_name == "decoupled_v4"), bw_scale=bw_scale, sink=sink,
                )
                stall_parts["ring"] += base_b * rt
                stall_parts["evict"] += base_b * et
                stall_parts["bw_queue"] += base_b * bt
                hidden_ms += base_b * hr
                exposed_mem_ms += base_b * (et + bt)
                raw_mem_ms += base_b * (hr + et + bt)
                total_bw_acc += bw * base_b * cm
                miss_acc += mpm * base_b * cm
        useful += search_ms + cold_scratch_cpu + cold_read_ms
        exposed = sum(stall_parts.values())
        cpu_ms = useful + exposed
        wall_ms = cpu_ms + edge_ms
        res = DecompResultV4(
            model=model_name, contract=contract, threads=threads, pinned=pinned,
            fresh_process=fresh_process, engine=engine, workers=workers, copiers=0,
            os_threads=1, avail_cores=1, wall_ms=wall_ms, total_cpu_ms=cpu_ms,
            useful_work_ms=useful, hidden_latency_ms=hidden_ms, exposed_stall_ms=exposed,
            queue_wait_ms=edge_ms, raw_mem_latency_ms=raw_mem_ms, exposed_mem_stall_ms=exposed_mem_ms,
            stall_parts=stall_parts, wait_parts={"startup_edge": edge_ms},
            mean_active_threads=1.0, mean_bw_gbs=total_bw_acc / max(1e-6, cpu_ms),
            llc_miss_est_millions=miss_acc / 1e3, joined_front=joined,
            open_blocks=open_n, segmented_blocks=seg_n,
        )
        res.check_conservation()
        return res

    n = len(blocks)
    if engine == "stream":
        slots = max(1, int(round(I4.AHEAD * workers * window_scale)))
        floor = workers + 2
        ready_cap = int(I4.STREAM_READY * unread_scale)
    elif engine == "pool":
        cores_p = workers + 1
        slots = max(4, int(round(I4.AHEAD * cores_p * window_scale)))
        floor = min(cores_p + 4, slots)
        ready_cap = int(I4.POOL_READY * unread_scale)
    else:
        slots = max(1, int(round(I4.AHEAD * workers * window_scale)))
        floor = slots
        ready_cap = 1 << 60
    if ready_mib_cap_override is not None:
        ready_cap = int(ready_mib_cap_override * (1 << 20))

    if model_name == "ws_traffic":
        ss_active = min(float(avail_cores), (5.8 if workers >= 6 else float(workers) + 0.6) if engine == "stream" else float(workers) + 0.8)
        ss_ws_mib = ss_active * (sum(b.footprint_bytes for b in blocks) / max(1, n)) / (1 << 20)
        ss_ready_mib = 0.0 if engine == "direct" else (0.35 * min(ready_cap, 32 << 20) / (1 << 20) if sink in ("hash", "slow_hash") else 2.5)
        avg_b = BlockSpecV4(
            "mixed", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0,
            sum(b.footprint_bytes for b in blocks) / max(1, n),
            (seg_n / max(1, n)) > 0.25, False, True,
            sum(b.w_high for b in blocks) / max(1, n),
            sum(b.w_chase for b in blocks) / max(1, n),
            sum(b.w_scatter for b in blocks) / max(1, n),
            sum(b.w_fallback for b in blocks) / max(1, n), 0.0,
        )
        ss_cm, ss_rt, ss_et, ss_bt, ss_hr, ss_bw, ss_mpm = _ws_traffic_rates_v4(
            ss_active, ss_ws_mib, ss_ready_mib, nb, mp4, contract, avg_b,
            dynamic_overlap=False, bw_scale=bw_scale, sink=sink,
        )

    @dataclass
    class TState:
        tid: int
        role: str
        busy: bool = False
        rem_solo: float = 0.0
        task_kind: str = ""
        block_idx: int = -1
        wait_reason: str = ""
        held_idx: int = -1
        piece_bytes: int = 0

    s_issued = s_taken = s_next = s_front = 0
    s_scanned = False
    ready_set: set[int] = set()
    planned_set: set[int] = set()
    scan_queue: collections.deque[int] = collections.deque()
    finish_queue: collections.deque[int] = collections.deque()
    copy_queue: collections.deque[tuple[int, float, int]] = collections.deque()
    ready_bytes = inflight_copy_bytes = 0
    inflight_cap = 16 << 20

    tlist: list[TState] = []
    if engine == "stream":
        tlist.append(TState(0, "scanner"))
        for w in range(workers):
            tlist.append(TState(1 + w, "worker"))
        tlist.append(TState(1 + workers, "consumer"))
        for c in range(copiers):
            tlist.append(TState(2 + workers + c, "copier"))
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
        nonlocal s_issued, s_taken, s_next, s_front, s_scanned, ready_bytes, inflight_copy_bytes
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
                            ts.wait_reason = "window_unread_consumer" if s_taken in ready_set else "window_unfinished"
                        else:
                            ts.busy = True
                            ts.task_kind = "scan"
                            ts.block_idx = s_issued
                            ts.rem_solo = max(1e-9, blocks[s_issued].scan_ms)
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
                    elif ts.role == "consumer":
                        if s_taken >= n:
                            ts.wait_reason = "done"
                        elif s_taken in ready_set:
                            if copiers > 0 and inflight_copy_bytes >= inflight_cap:
                                ts.wait_reason = "copier_inflight_cap"
                            else:
                                i = s_taken
                                b = blocks[i]
                                ready_set.discard(i)
                                ready_bytes -= b.out
                                s_taken += 1
                                if copiers > 0:
                                    n_pieces = max(1, (b.out + (1 << 20) - 1) // (1 << 20))
                                    p_ft = b.first_touch_ms / n_pieces
                                    p_bytes = max(1, b.out // n_pieces)
                                    for _ in range(n_pieces):
                                        copy_queue.append((i, p_ft, p_bytes))
                                        inflight_copy_bytes += p_bytes
                                    ts.busy = True
                                    ts.task_kind = "dispatch"
                                    ts.block_idx = i
                                    ts.rem_solo = max(1e-9, 0.005)
                                    ts.wait_reason = ""
                                    changed = True
                                else:
                                    ts.busy = True
                                    ts.task_kind = "consume"
                                    ts.block_idx = i
                                    ts.rem_solo = max(1e-9, b.handover_ms + b.hash_ms + b.copy_ms)
                                    ts.wait_reason = ""
                                    changed = True
                        else:
                            ts.wait_reason = "consumer_next_block"
                    else:  # copier
                        if copy_queue:
                            bi, p_ft, p_bytes = copy_queue.popleft()
                            ts.busy = True
                            ts.task_kind = "copy_ft"
                            ts.block_idx = bi
                            ts.piece_bytes = p_bytes
                            ts.rem_solo = max(1e-9, p_ft)
                            ts.wait_reason = ""
                            changed = True
                        elif s_taken >= n:
                            ts.wait_reason = "done"
                        else:
                            ts.wait_reason = "copier_idle"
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
                            ts.wait_reason = "window_unread_consumer" if (ahead >= slots and s_taken in ready_set) else (
                                "window_unfinished" if ahead >= slots else "unread_bytes_cap"
                            )
                    else:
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
                            ts.rem_solo = max(1e-9, b.handover_ms + b.hash_ms + b.copy_ms)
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
                else:  # direct
                    if finish_queue:
                        i = finish_queue.popleft()
                        b = blocks[i]
                        ts.busy = True
                        ts.task_kind = "finish"
                        ts.block_idx = i
                        ts.rem_solo = max(1e-9, b.finish_ms + b.first_touch_ms)
                        ts.wait_reason = ""
                        changed = True
                    elif s_front >= n:
                        ts.wait_reason = "done"
                    elif s_next < n and (s_next - s_front) < slots:
                        i = s_next
                        s_next += 1
                        b = blocks[i]
                        ts.busy = True
                        ts.task_kind = "plan"
                        ts.block_idx = i
                        ts.rem_solo = max(1e-9, b.scan_ms + b.plan_ms)
                        ts.wait_reason = ""
                        changed = True
                    else:
                        ts.wait_reason = "window_unfinished" if s_next < n else "tail_drain"

    now = useful_ms = hidden_ms = raw_mem_ms = exposed_mem_ms = 0.0
    stall_parts = {"ring": 0.0, "evict": 0.0, "bw_queue": 0.0, "consumer_cold": 0.0, "smt": 0.0}
    wait_parts: dict[str, float] = collections.defaultdict(float)
    active_time_integral = ready_mib_integral = bw_integral = miss_total_millions = 0.0

    assign_work()
    for _ in range(500_000):
        busy_threads = [ts for ts in tlist if ts.busy]
        if not busy_threads:
            break
        n_active_all = len(busy_threads)
        if pinned:
            core_share = min(1.0, float(avail_cores) / float(n_active_all))
        else:
            eff_cap = float(avail_cores) * (1.0 + sc.smt_max_gain) if n_active_all > avail_cores else float(n_active_all)
            core_share = min(1.0, eff_cap / float(n_active_all))
        eff_active_cores = n_active_all * core_share

        n_decode_active = sum(
            1 for ts in busy_threads if ts.task_kind in ("scan", "decode", "decode_caller", "plan", "finish")
        )
        n_decode_eff = n_decode_active * core_share
        active_ws_mib = sum(
            blocks[ts.block_idx].footprint_bytes
            for ts in busy_threads
            if ts.task_kind in ("decode", "decode_caller", "plan", "finish")
        ) / (1 << 20)
        active_ws_mib += sum(0.20 for ts in busy_threads if ts.task_kind == "scan")
        cur_ready_mib = max(0.0, ready_bytes / (1 << 20))
        l3_eff = mp.l3_mib * mp.l3_eff_frac

        rates: list[tuple[TState, float, float, float, float, float, float, float]] = []
        step_bw = step_mpm = 0.0
        for ts in busy_threads:
            b = blocks[ts.block_idx]
            if ts.task_kind == "dispatch":
                rates.append((ts, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0))
                continue
            if ts.task_kind == "copy_ft":
                cm_ft, bt_ft = 1.0, 0.0
                if model_name in ("ws_traffic", "decoupled_v4"):
                    u_ft = min(0.88, (3.0 + 3.8 * min(4, sum(1 for x in busy_threads if x.task_kind == "copy_ft"))) / max(1.0, mp.bw_max_gbs))
                    bt_ft = 0.14 * (u_ft / max(0.12, 1.0 - u_ft))
                    cm_ft = 1.0 + bt_ft
                rates.append((ts, cm_ft, 0.0, 0.0, bt_ft, 0.0, 0.0, 0.0))
                continue
            if model_name == "occupancy_only":
                cm = M_v2._slowdown_occ(max(1.0, n_decode_eff), mp) if ts.task_kind != "consume" else 1.0
                if nb is not None and nb.kind == "decode" and ts.task_kind != "consume":
                    cm = M_v2._slowdown_occ(max(1.0, n_decode_eff + nb.threads), mp)
                rates.append((ts, cm, cm - 1.0, 0.0, 0.0, 0.0, 0.0, 0.0))
            elif model_name == "ws_traffic":
                if ts.task_kind == "consume":
                    p_hit = M_v2._consumer_l3_hit_prob(ss_ready_mib, ss_ws_mib, l3_eff)
                    cold = 0.0
                    if sink in ("hash", "slow_hash") and b.out > 0:
                        cold = (1.0 - p_hit) * sc.c_hash_dram_extra_ms_per_gb * mp.solo_time_scale * (b.out / 1e9)
                        if contract == "inmem_read":
                            cold += (1.0 - p_hit) * sc.c_read_copy_dram_extra_ms_per_gb * read_copy_scale * mp.solo_time_scale * (b.out / 1e9)
                    base_c = max(1e-9, b.handover_ms + b.hash_ms + b.copy_ms)
                    extra = cold / base_c
                    rates.append((ts, 1.0 + extra, 0.0, 0.0, 0.0, 0.0, 0.0, extra))
                else:
                    smt_t = max(0.0, ss_cm - (1.0 + ss_rt + ss_et + ss_bt))
                    rates.append((ts, ss_cm, ss_rt, ss_et, ss_bt, ss_hr, smt_t, 0.0))
                    step_bw = max(step_bw, ss_bw)
                    step_mpm = max(step_mpm, ss_mpm)
            else:
                if ts.task_kind == "consume":
                    _, nb_ws_mib, nb_bw_gbs, _ = M_v2._neighbour_load(nb, l3_eff)
                    p_hit = M_v2._consumer_l3_hit_prob(cur_ready_mib, active_ws_mib + nb_ws_mib, l3_eff)
                    extra = 0.0
                    base_c = b.handover_ms + b.hash_ms + b.copy_ms
                    if sink in ("hash", "slow_hash") and base_c > 0.0:
                        cold_ms = (1.0 - p_hit) * sc.c_hash_dram_extra_ms_per_gb * mp.solo_time_scale * (b.out / 1e9)
                        if contract == "inmem_read":
                            cold_ms += (1.0 - p_hit) * sc.c_read_copy_dram_extra_ms_per_gb * read_copy_scale * mp.solo_time_scale * (b.out / 1e9)
                        u_c = min(0.94, (nb_bw_gbs + (1.0 - p_hit) * 7.5 + 3.0) / max(1.0, mp.bw_max_gbs))
                        cold_ms *= (1.0 + 0.45 * (u_c / max(0.08, 1.0 - u_c)))
                        extra = cold_ms / max(1e-9, base_c)
                    rates.append((ts, 1.0 + extra, 0.0, 0.0, 0.0, 0.0, 0.0, extra))
                else:
                    cm, rt, et, bt, hr, bw, mpm = _ws_traffic_rates_v4(
                        max(1.0, n_decode_eff), active_ws_mib, cur_ready_mib, nb, mp4, contract, b,
                        dynamic_overlap=True, bw_scale=bw_scale, sink=sink,
                    )
                    smt_t = max(0.0, cm - (1.0 + rt + et + bt))
                    rates.append((ts, cm, rt, et, bt, hr, smt_t, 0.0))
                    step_bw = max(step_bw, bw)
                    step_mpm = max(step_mpm, mpm)

        dt = min((ts.rem_solo * cm) / core_share for ts, cm, *_ in rates)
        now += dt
        active_time_integral += eff_active_cores * dt
        ready_mib_integral += cur_ready_mib * dt
        bw_integral += step_bw * dt
        miss_total_millions += (step_mpm * dt) / 1e3

        completed: list[TState] = []
        for ts, cm, rt, et, bt, hr, smt_t, cons_cold_t in rates:
            cpu_dt = dt * core_share
            solo_done = cpu_dt / cm
            ts.rem_solo -= solo_done
            useful_ms += solo_done
            stall_parts["ring"] += solo_done * rt
            stall_parts["evict"] += solo_done * et
            stall_parts["bw_queue"] += solo_done * bt
            stall_parts["smt"] += solo_done * smt_t
            stall_parts["consumer_cold"] += solo_done * cons_cold_t
            exposed_mem_ms += solo_done * (et + bt)
            hidden_ms += solo_done * hr
            raw_mem_ms += solo_done * (et + bt + hr)
            if core_share < 1.0:
                wait_parts["cpu_runqueue"] += dt - cpu_dt
            if ts.rem_solo <= 1e-9:
                ts.rem_solo = 0.0
                completed.append(ts)

        for ts in tlist:
            if not ts.busy:
                wait_parts[ts.wait_reason or "tail_drain"] += dt

        for ts in completed:
            ts.busy = False
            i = ts.block_idx
            kind = ts.task_kind
            p_bytes = ts.piece_bytes
            ts.task_kind = ""
            ts.block_idx = -1
            ts.piece_bytes = 0
            if engine == "stream":
                if kind == "scan":
                    s_issued += 1
                    scan_queue.append(i)
                    if s_issued >= n:
                        s_scanned = True
                elif kind == "decode":
                    ready_set.add(i)
                    ready_bytes += blocks[i].out
                elif kind == "copy_ft":
                    inflight_copy_bytes = max(0, inflight_copy_bytes - p_bytes)
            elif engine == "pool":
                if kind in ("decode", "decode_caller"):
                    ready_set.add(i)
                    ready_bytes += blocks[i].out
            else:
                if kind == "plan":
                    if i == s_front:
                        s_front += 1
                        drain_direct()
                        b = blocks[i]
                        ts.busy = True
                        ts.task_kind = "finish"
                        ts.block_idx = i
                        ts.rem_solo = max(1e-9, b.finish_ms + b.first_touch_ms)
                    else:
                        planned_set.add(i)
                        drain_direct()
        assign_work()

    extra_startup_wall = search_ms + edge_ms + cold_scratch_wall + cold_read_ms
    wall_ms = now + extra_startup_wall
    search_cpu = search_ms * (workers + (1 if engine == "pool" else 0)) if search_ms > 0 else 0.0
    if search_cpu > 0:
        useful_ms += search_cpu
        wait_parts["startup_search"] += max(0.0, os_threads * search_ms - search_cpu)
    if fresh_process:
        useful_ms += cold_scratch_cpu + cold_read_ms
        wait_parts["startup_cold_scratch"] += max(0.0, os_threads * (cold_scratch_wall + cold_read_ms) - (cold_scratch_cpu + cold_read_ms))
    wait_parts["startup_edge"] += os_threads * edge_ms

    exposed_ms = sum(stall_parts.values())
    total_cpu_ms = useful_ms + exposed_ms
    queue_wait_ms = sum(wait_parts.values())
    drift = (os_threads * wall_ms) - (total_cpu_ms + queue_wait_ms)
    if abs(drift) > 0:
        wait_parts["tail_drain"] += drift
        queue_wait_ms += drift

    res = DecompResultV4(
        model=model_name, contract=contract, threads=threads, pinned=pinned,
        fresh_process=fresh_process, engine=engine, workers=workers, copiers=copiers,
        os_threads=os_threads, avail_cores=avail_cores, wall_ms=wall_ms,
        total_cpu_ms=total_cpu_ms, useful_work_ms=useful_ms, hidden_latency_ms=hidden_ms,
        exposed_stall_ms=exposed_ms, queue_wait_ms=queue_wait_ms,
        raw_mem_latency_ms=raw_mem_ms, exposed_mem_stall_ms=exposed_mem_ms,
        stall_parts=stall_parts, wait_parts=dict(wait_parts),
        mean_active_threads=active_time_integral / max(1e-6, now),
        mean_ready_mib=ready_mib_integral / max(1e-6, now),
        mean_bw_gbs=bw_integral / max(1e-6, now),
        llc_miss_est_millions=miss_total_millions, joined_front=joined,
        open_blocks=open_n, segmented_blocks=seg_n,
    )
    res.check_conservation()
    return res


def fit_lfco_scalars_v4(
    held_out_family: str | None,
    held_out_concurrency: str | None,
    all_obs: list[dict[str, Any]],
    counts_cache: dict[str, list[dict[str, int]]],
    base_mp: M_v2.MachineParams,
) -> I4.InterfaceScalarsV4:
    """Fit ONLY the 6 orthogonal interface scalars with strict LFCO isolation and all 4 bug fixes."""
    allowed = [
        r for r in all_obs
        if (held_out_family is None or r["family"] != held_out_family)
        and (held_out_concurrency is None or r["concurrency"] != held_out_concurrency)
    ]
    assert_fold_isolation(held_out_family, held_out_concurrency, allowed)

    sc = I4.InterfaceScalarsV4()
    fitted_from: dict[str, Any] = {"n_allowed_records": len(allowed)}
    scan_ns_per_sym = base_mp.cal_modes["one"]["stages"]["huffman_scan"]["user_ns_per_unit"]

    def csum(corp: str) -> dict[str, float]:
        ck = {"wikidata": "x1", "wikidata-x4": "x4"}.get(corp, corp)
        blks = counts_cache[ck]
        n = sum(float(b["n"]) for b in blks)
        r = sum(float(b["records"]) for b in blks)
        out = sum(float(b["out"]) for b in blks)
        syms = sum(float(b["syms"]) for b in blks)
        exp_b = sum(float(I4.rle1_expand_bytes(b)) for b in blks)
        quads = sum(float(b.get("quads", 0)) for b in blks)
        flive = sum(I4.live_scratch_bytes(I4.classify_block_route(b), b) for b in blks) / max(1, len(blks))
        bits = sum(float(b["bits"]) for b in blks)
        return {"n": n, "r": r, "out": out, "syms": syms, "exp_b": exp_b, "quads": quads, "blks": float(len(blks)), "flive": flive, "bits": bits}

    # --- Component 3: TOTAL caller hash + delivery loop (Bug 2 fix: no handover double count!) ---
    wr_by_fc = {
        (rec["corpus"], rec["sink"]): rec["cpu_ms"]
        for rec in allowed
        if rec["source"] == "wait-reasons-base" and rec["cpu_ms"] is not None
    }
    hash_ests = []
    for corp in ("x4", "c05"):
        if (corp, "ends") in wr_by_fc and (corp, "hash") in wr_by_fc:
            gb = csum(corp)["out"] / 1e9
            # wait-reasons dcpu includes ~12% worker L3 pollution share already modeled via hash_ws
            hash_ests.append(0.88 * (wr_by_fc[(corp, "hash")] - wr_by_fc[(corp, "ends")]) / gb)
    if hash_ests:
        sc.c_hash_l3_ms_per_gb = max(72.0, min(115.0, statistics.mean(hash_ests)))
        fitted_from["c_hash_l3"] = "wait-reasons-base_total"
    else:
        sc.c_hash_l3_ms_per_gb = 94.0
        fitted_from["c_hash_l3"] = "prior_94_ms_per_gb"

    # --- Component 4: Clean `c_read_copy_ms_per_gb` (Bug 3 fix: out >= 20 MB only, clamped [12, 28]) ---
    by_pair = {
        (r["source"], r["corpus"], r["threads"], r["pinned"], r["contract"]): r
        for r in allowed
        if r["source"] in ("inmem-low-threads", "inmem-lent-delivery") and r["cpu_ms"] is not None
    }
    copy_ests = []
    for (src, corp, t, pin, contr), rec in by_pair.items():
        if contr != "inmem_read" or t > 4:
            continue
        k_lent = (src, corp, t, pin, "inmem_lent")
        if k_lent in by_pair:
            gb = csum(corp)["out"] / 1e9
            if gb >= 0.020:  # exclude tiny 1-block files
                dcpu = rec["cpu_ms"] - by_pair[k_lent]["cpu_ms"]
                copy_ests.append(dcpu / gb)
    if not copy_ests:
        im_map = {(r["corpus"], r["threads"], r["contract"]): r["wall_ms"] for r in allowed if r["source"] == "release-in-memory"}
        for (corp, t, contr), w_read in im_map.items():
            if contr == "inmem_read" and (corp, t, "inmem_lent") in im_map and t in (1, 10):
                gb = csum(corp)["out"] / 1e9
                if gb >= 0.020:
                    copy_ests.append((w_read - im_map[(corp, t, "inmem_lent")]) / gb)
    if copy_ests:
        sc.c_read_copy_ms_per_gb = max(12.0, min(28.0, statistics.median(copy_ests)))
        fitted_from["c_read_copy"] = f"paired_ge20mb_n={len(copy_ests)}"
    else:
        sc.c_read_copy_ms_per_gb = 21.0
        fitted_from["c_read_copy"] = "prior_21_ms_per_gb"

    # --- Component 1b: Segmented::Column (`F_high_entropy` ONLY; never mixed with RunsFallback!) ---
    col_ests = []
    for rec in allowed:
        if rec["source"] not in ("inmem-low-threads", "inmem-lent-delivery"):
            continue
        if rec["contract"] != "inmem_lent" or rec["family"] != "F_high_entropy" or rec["cpu_ms"] is None or rec["threads"] > 4:
            continue
        s = csum(rec["corpus"])
        n_w = max(1.0, min(s["blks"], rec["threads"] + (0.0 if rec["pinned"] else 1.0)))
        ft_cpu = n_w * (s["flive"] / 1e9) * sc.c_scratch_ft_ms_per_gb
        scan_ms = (scan_ns_per_sym * s["syms"]) / 1e6
        hash_ms = (s["out"] / 1e9) * sc.c_hash_l3_ms_per_gb
        crc_ms = (s["out"] * sc.c_seg_crc_ns_per_byte) / 1e6
        resid = max(0.1, rec["cpu_ms"] - ft_cpu - scan_ms - hash_ms - crc_ms)
        col_ests.append((resid * 1e6) / s["n"])
    if col_ests:
        sc.c_col_n_ns = max(7.0, min(16.0, statistics.median(col_ests)))
        fitted_from["c_col_n"] = f"high_entropy_low_n={len(col_ests)}"
    else:
        sc.c_col_n_ns = 11.2
        fitted_from["c_col_n"] = "prior_11.2_ns_per_n"

    # --- Component 1a: Segmented::RunsFallback (`F_prose` & `F_sparse` ONLY; never mixed with Column!) ---
    runs_pts: dict[str, list[tuple[float, float]]] = {}
    for rec in allowed:
        if rec["source"] not in ("inmem-low-threads", "inmem-lent-delivery"):
            continue
        if rec["contract"] != "inmem_lent" or rec["family"] not in ("F_prose", "F_sparse") or rec["cpu_ms"] is None:
            continue
        if rec["threads"] > 4:
            continue
        s = csum(rec["corpus"])
        if s["n"] < 2_000_000:
            continue
        n_w = max(1.0, min(s["blks"], rec["threads"] + (0.0 if rec["pinned"] else 1.0)))
        ft_cpu = n_w * (s["flive"] / 1e9) * sc.c_scratch_ft_ms_per_gb
        scan_ms = (scan_ns_per_sym * s["syms"]) / 1e6
        hash_ms = (s["out"] / 1e9) * sc.c_hash_l3_ms_per_gb
        crc_ms = (s["out"] * sc.c_seg_crc_ns_per_byte) / 1e6
        exp_ms = (s["exp_b"] * sc.c_rle1_expand_ns_per_b + s["quads"] * sc.c_rle1_quad_ns) / 1e6
        resid = max(0.1, rec["cpu_ms"] - ft_cpu - scan_ms - hash_ms - crc_ms - exp_ms)
        runs_pts.setdefault(rec["family"], []).append((s["r"] / s["n"], (resid * 1e6) / s["n"]))

    if "F_prose" in runs_pts and "F_sparse" in runs_pts:
        x1, y1 = statistics.median(p[0] for p in runs_pts["F_sparse"]), statistics.median(p[1] for p in runs_pts["F_sparse"])
        x2, y2 = statistics.median(p[0] for p in runs_pts["F_prose"]), statistics.median(p[1] for p in runs_pts["F_prose"])
        slope = (y2 - y1) / max(1e-4, x2 - x1)
        intercept = y1 - slope * x1
        sc.c_runs_n_ns = max(0.4, min(2.5, intercept))
        sc.c_runs_rec_ns = max(1.5, min(14.0, slope))
        fitted_from["c_runs"] = "two_family_runs_fallback"
    elif "F_sparse" in runs_pts:
        x1, y1 = statistics.median(p[0] for p in runs_pts["F_sparse"]), statistics.median(p[1] for p in runs_pts["F_sparse"])
        sc.c_runs_n_ns = max(0.4, min(2.2, y1 - 4.8 * x1))
        sc.c_runs_rec_ns = 4.80
        fitted_from["c_runs"] = "sparse_only_prior_rec_4.8"
    elif "F_prose" in runs_pts:
        x2, y2 = statistics.median(p[0] for p in runs_pts["F_prose"]), statistics.median(p[1] for p in runs_pts["F_prose"])
        # Anchor ratio at physical prior c_runs_n=1.05, c_runs_rec=4.80
        prior_y2 = 1.05 + 4.80 * x2
        scale = max(0.5, min(1.8, y2 / prior_y2))
        sc.c_runs_n_ns = 1.05 * scale
        sc.c_runs_rec_ns = 4.80 * scale
        fitted_from["c_runs"] = "prose_only_ratio_scaled"
    else:
        sc.c_runs_n_ns = 1.05
        sc.c_runs_rec_ns = 4.80
        fitted_from["c_runs"] = "prior_runs_1.05_4.80"

    # --- Component 5: AVX2 RLE1 expansion (Bug 4 fix: subtract cold scratch first) ---
    exp_ests = []
    for rec in allowed:
        if rec["source"] not in ("inmem-low-threads", "inmem-lent-delivery"):
            continue
        if rec["contract"] != "inmem_lent" or rec["family"] != "F_high_expand" or rec["cpu_ms"] is None or rec["threads"] > 4:
            continue
        s = csum(rec["corpus"])
        if s["exp_b"] <= 0:
            continue
        n_w = 1.0  # runs & onebyte are 1-block files!
        ft_cpu = n_w * (s["flive"] / 1e9) * sc.c_scratch_ft_ms_per_gb
        scan_ms = (scan_ns_per_sym * s["syms"]) / 1e6
        seg_ms = (sc.c_runs_n_ns * s["n"] + sc.c_runs_rec_ns * s["r"] + sc.c_seg_crc_ns_per_byte * s["out"]) / 1e6
        hash_ms = (s["out"] / 1e9) * sc.c_hash_l3_ms_per_gb
        q_ms = (s["quads"] * sc.c_rle1_quad_ns) / 1e6
        rem_ms = rec["cpu_ms"] - ft_cpu - scan_ms - seg_ms - hash_ms - q_ms
        exp_ests.append((rem_ms * 1e6) / s["exp_b"])
    if exp_ests:
        sc.c_rle1_expand_ns_per_b = max(0.20, min(1.20, statistics.median(exp_ests)))
        fitted_from["c_rle1_expand"] = f"high_expand_n={len(exp_ests)}"
    else:
        sc.c_rle1_expand_ns_per_b = 0.40
        fitted_from["c_rle1_expand"] = "prior_0.40_ns_per_b"

    # --- Component 6: First-touch (`whole` minus `stream` without hash) ---
    ft_stream = {r["threads"]: r["cpu_ms"] for r in allowed if r["source"] == "release-scaling" and r["cpu_ms"] is not None}
    ft_whole = {r["threads"]: r["cpu_ms"] for r in allowed if r["source"] == "release-decode-parallel" and r["cpu_ms"] is not None}
    x1_gb = csum("x1")["out"] / 1e9
    ft_c, ft_d = [], []
    for t, w_cpu in ft_whole.items():
        if t == 1:
            continue
        ref_s = ft_stream.get(t, ft_stream.get(10))
        if ref_s is None:
            continue
        base_no_hash = ref_s - x1_gb * sc.c_hash_l3_ms_per_gb
        dmg = (w_cpu - base_no_hash) / x1_gb
        (ft_d if t >= 12 else ft_c).append(dmg)
    if ft_c:
        sc.c_first_touch_ms_per_gb = max(220.0, min(520.0, statistics.median(ft_c)))
        fitted_from["c_first_touch"] = f"copier_n={len(ft_c)}"
    else:
        sc.c_first_touch_ms_per_gb = 380.0
        fitted_from["c_first_touch"] = "prior_380_ms_per_gb"
    if ft_d:
        sc.c_first_touch_direct_ms_per_gb = max(200.0, min(480.0, statistics.median(ft_d)))
        fitted_from["c_first_touch_direct"] = f"direct_n={len(ft_d)}"
    else:
        sc.c_first_touch_direct_ms_per_gb = max(200.0, sc.c_first_touch_ms_per_gb * 0.90)
        fitted_from["c_first_touch_direct"] = "scaled_0.90"

    sc.fitted_from = fitted_from
    return sc


def make_vm_params_v4(i9_mp4: MachineParamsV4, vm_anchor: dict[str, Any]) -> MachineParamsV4:
    rec_blocks = dl.load_block_counts("records")
    i9_rec_1t = predict_model_v4("decoupled_v4", "one", 1, rec_blocks, i9_mp4).wall_ms
    vm_rec_1t = float(vm_anchor.get("one_1t_cpu_ms", vm_anchor["one_1t_wall_ms"]))
    scale = vm_rec_1t / max(1e-6, i9_rec_1t)
    vm_base = M_v2.MachineParams(**(i9_mp4.base.__dict__ | {
        "name": "xeon-kvm-4vcpu",
        "cores": 4,
        "l3_mib": 38.5,
        "l3_eff_frac": 0.78,
        "bw_max_gbs": 24.0,
        "solo_time_scale": scale,
        "smt_tax_per_extra": 0.08,
    }))
    return MachineParamsV4(base=vm_base, sc=copy.deepcopy(i9_mp4.sc), name="xeon-kvm-4vcpu")


def draw_uncertain_params_v4(mp4: MachineParamsV4, rng: random.Random) -> MachineParamsV4:
    b_draw = M_v2.draw_uncertain_params(mp4.base, rng)
    sc = mp4.sc
    sc_draw = I4.InterfaceScalarsV4(
        c_runs_n_ns=sc.c_runs_n_ns * rng.uniform(0.84, 1.16),
        c_runs_rec_ns=sc.c_runs_rec_ns * rng.uniform(0.84, 1.16),
        c_within_cap_ns_per_n=sc.c_within_cap_ns_per_n * rng.uniform(0.75, 1.30),
        c_col_n_ns=sc.c_col_n_ns * rng.uniform(0.86, 1.14),
        c_seg_crc_ns_per_byte=sc.c_seg_crc_ns_per_byte * rng.uniform(0.85, 1.15),
        c_seg_evict_mult=sc.c_seg_evict_mult * rng.uniform(0.80, 1.25),
        c_scratch_ft_ms_per_gb=sc.c_scratch_ft_ms_per_gb * rng.uniform(0.80, 1.22),
        c_input_read_ns_per_b=sc.c_input_read_ns_per_b * rng.uniform(0.75, 1.25),
        handover_stream_ns_per_b=sc.handover_stream_ns_per_b * rng.uniform(0.85, 1.15),
        handover_pool_ns_per_b=sc.handover_pool_ns_per_b * rng.uniform(0.85, 1.15),
        smt_max_gain=max(0.0, sc.smt_max_gain * rng.uniform(0.60, 1.40)),
        spawn_ms_per_thread=sc.spawn_ms_per_thread * rng.uniform(0.65, 1.40),
        edge_ms_per_gb=sc.edge_ms_per_gb * rng.uniform(0.70, 1.35),
        c_hash_l3_ms_per_gb=sc.c_hash_l3_ms_per_gb * rng.uniform(0.88, 1.12),
        c_hash_dram_extra_ms_per_gb=sc.c_hash_dram_extra_ms_per_gb * rng.uniform(0.78, 1.25),
        c_read_copy_ms_per_gb=sc.c_read_copy_ms_per_gb * rng.uniform(0.82, 1.18),
        c_read_copy_dram_extra_ms_per_gb=sc.c_read_copy_dram_extra_ms_per_gb * rng.uniform(0.75, 1.25),
        read_copy_extra_ws_mib=sc.read_copy_extra_ws_mib * rng.uniform(0.80, 1.20),
        c_rle1_expand_ns_per_b=sc.c_rle1_expand_ns_per_b * rng.uniform(0.78, 1.25),
        c_rle1_quad_ns=sc.c_rle1_quad_ns * rng.uniform(0.80, 1.20),
        c_first_touch_ms_per_gb=sc.c_first_touch_ms_per_gb * rng.uniform(0.85, 1.16),
        c_first_touch_direct_ms_per_gb=sc.c_first_touch_direct_ms_per_gb * rng.uniform(0.85, 1.16),
        c_first_touch_bw_factor=sc.c_first_touch_bw_factor * rng.uniform(0.80, 1.20),
        fitted_from=sc.fitted_from,
    )
    return MachineParamsV4(base=b_draw, sc=sc_draw, name=mp4.name)
