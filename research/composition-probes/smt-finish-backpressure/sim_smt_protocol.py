#!/usr/bin/env python3
"""Event-driven, priced SMT Finish-split protocol replay using real Wikidata x4 block distributions.

Models asymmetric SMT sibling contention (alpha_P, alpha_F), exact continuous-time rate changes
per physical core, ordered-offset front peeling, slot AND byte-budget backpressure, sibling-local
vs global FIFO handoff, cross-core Buffer transfer cost, L3 pending-window pressure, Mutex/Condvar
wakeup cost, extra turbo drop, and fixed serial scan/join residual.

All numbers are analytical/replay projections calibrated to archived i9-10900K telemetry
(v0.5.38 = 125.77 ms / 1,209.2 core-ms). This script never claims measured i9 SMT speedups.
"""
from __future__ import annotations

import heapq
import json
import math
import statistics
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
AUDIT_PATH = HERE / "results" / "block-audit.json"
OUT_PATH = HERE / "results" / "sim-smt-results.json"

I9_BASE_WALL_MS = 125.77
I9_BASE_CORE_MS = 1209.2
I9_PROMOTE_5PCT_MS = I9_BASE_WALL_MS * 0.95  # 119.48 ms
I9_TARGET_10GBS_MS = 83.88
I9_SERIAL_RESIDUAL_US = 4850.0  # 125.77 - 1209.2/10 = 4.85 ms (magic_scan + spawn/join + valid)
MEAN_OPEN_BUF_BYTES = 342.75 * 1024.0


@dataclass(frozen=True)
class SimCfg:
    protocol: str          # "homo", "global_strict", "global_elastic", "sibling_local"
    p_workers: int = 10
    f_workers: int = 0     # 0 for homo
    window_slots: int = 40
    window_bytes: int = 10**9
    alpha_p: float = 1.20  # Plan slowdown when sibling runs Finish
    alpha_f: float = 1.30  # Finish slowdown when sibling runs Plan
    c_xfer_us: float = 15.0  # Cross-core Buffer move cost per mean Open block (342.75 KiB)
    l3_lambda: float = 0.04  # Extra Plan slowdown at 20 MiB pending vs 4 MiB knee
    c_lock_us: float = 0.25  # Per Mutex acquire
    c_wake_us: float = 3.5   # Per futex_wake syscall (waiter-counted)
    notify_all_herd: bool = False  # Model probe.rs notify_all bug
    turbo_extra: float = 0.0  # Extra wall factor when SMT siblings run (e.g. 0.02 = +2%)
    serial_us: float = I9_SERIAL_RESIDUAL_US
    local_cap: int = 4     # Per-sibling local emit queue cap for sibling_local
    steal_threshold: int = 1  # Min queued items in another sibling's local queue before stealing


@dataclass
class Job:
    kind: str  # "P" or "F"
    idx: int
    rem: float
    orig: float
    owner_core: int
    buf_bytes: int
    from_cross_core: bool


def load_x4_blocks(use_deq: bool = True) -> list[dict]:
    data = json.loads(AUDIT_PATH.read_text())
    x1 = data["blocks_x1"]
    pkey = "plan_deq_us" if use_deq else "plan_min4_us"
    blocks = []
    for copy in range(4):
        for b in x1:
            blocks.append({
                "is_open": b["is_open"],
                "plan_raw": b[pkey],
                "finish_raw": b["ffresh_min5_us"],
                "buf_bytes": b["buf_bytes"],
                "out_bytes": b["out_bytes"],
            })
    return blocks


def scale_scenario(blocks: list[dict], plan_core_ms: float, finish_core_ms: float) -> tuple[list[float], list[float], list[int]]:
    sum_p = sum(b["plan_raw"] for b in blocks)
    sum_f = sum(b["finish_raw"] for b in blocks)
    sp = (plan_core_ms * 1000.0) / sum_p
    sf = (finish_core_ms * 1000.0) / sum_f
    return (
        [b["plan_raw"] * sp for b in blocks],
        [b["finish_raw"] * sf for b in blocks],
        [b["buf_bytes"] for b in blocks],
    )


def simulate(plan_us: list[float], finish_us: list[float], buf_bytes: list[int], cfg: SimCfg) -> dict:
    n = len(plan_us)
    p_n = cfg.p_workers
    f_n = cfg.f_workers if cfg.protocol != "homo" else 0
    is_homo = cfg.protocol == "homo"

    # Active jobs per physical core: p_active[c] (0..p_n-1), f_active[c] (0..f_n-1)
    p_active: list[Job | None] = [None] * p_n
    f_active: list[Job | None] = [None] * p_n  # Finish thread on sibling of core c

    # Shared state
    next_plan = 0
    front = 0
    planned_done: list[tuple[int, int] | None] = [None] * n  # (owner_core, buf_bytes)
    pending_slots = 0
    pending_bytes = 0

    # Ready-to-emit queues (after ordered front peel)
    # In sibling_local, emit_local[c] holds blocks peeled for core c's sibling (c < f_n);
    # emit_global holds overflow blocks or global_fifo blocks.
    emit_local: list[list[tuple[int, int, int]]] = [[] for _ in range(p_n)]  # (idx, owner_core, buf_bytes)
    emit_global: list[tuple[int, int, int]] = []

    # Telemetry
    peak_pending_slots = 0
    peak_pending_bytes = 0
    peak_emit_total = 0
    cross_core_handoffs = 0
    total_lock_ops = 0
    total_wake_ops = 0
    total_xfer_us = 0.0
    p_busy_time = 0.0
    f_busy_time = 0.0
    paired_time = 0.0
    p_solo_time = 0.0
    f_solo_time = 0.0
    weighted_l3_pen = 0.0
    plan_work_sum = 0.0
    plan_wait_hol_time = 0.0
    plan_wait_slots = 0
    finish_idle_time = 0.0
    sync_penalty_total = 0.0

    def cur_l3_factor() -> float:
        if cfg.l3_lambda <= 0.0:
            return 1.0
        mib = (pending_bytes + sum(j.buf_bytes for j in p_active if j is not None) * 0.0) / (1024.0 * 1024.0)
        # Note: active decoder L3 footprint is already in base; charge excess pending Buffer residency > 4 MiB knee
        excess = max(0.0, mib - 4.0)
        return 1.0 + cfg.l3_lambda * (excess / 16.0)

    def core_rates(c: int, l3_fac: float) -> tuple[float, float]:
        hp = p_active[c] is not None
        hf = f_active[c] is not None
        if hp and hf:
            rp = 1.0 / (cfg.alpha_p * l3_fac)
            rf = 1.0 / cfg.alpha_f
            return rp, rf
        elif hp:
            return 1.0 / l3_fac, 0.0
        elif hf:
            return 0.0, 1.0
        return 0.0, 0.0

    def peel_front() -> None:
        nonlocal front, pending_slots, pending_bytes, total_wake_ops, peak_emit_total
        while front < n and planned_done[front] is not None:
            if is_homo:
                # In homo, peel happens directly inside take() below — leave in planned_done
                return
            # Bound total peeled-but-not-yet-started emit backlog for sibling_local
            owner, bsz = planned_done[front]  # type: ignore[misc]
            if cfg.protocol == "sibling_local":
                if owner < f_n and len(emit_local[owner]) < cfg.local_cap:
                    emit_local[owner].append((front, owner, bsz))
                elif len(emit_global) < cfg.window_slots:
                    emit_global.append((front, owner, bsz))
                else:
                    return
                planned_done[front] = None
                front += 1
                pending_slots -= 1
                pending_bytes -= bsz
                # Wake target or idle Finish
                if f_active[owner] is None and owner < f_n:
                    total_wake_ops += 1
            else:
                # Global FIFO: leave in planned_done until a Finish (or elastic Plan) pulls front
                return
            cur_emit = len(emit_global) + sum(len(q) for q in emit_local)
            if cur_emit > peak_emit_total:
                peak_emit_total = cur_emit

    def can_admit_plan() -> bool:
        if next_plan >= n:
            return False
        if next_plan - front >= cfg.window_slots:
            return False
        # Deadlock-free byte backpressure: always admit the head-of-line block even if > window_bytes
        if next_plan > front and pending_bytes >= cfg.window_bytes:
            return False
        return True

    def make_finish_job(idx: int, owner: int, bsz: int, run_core: int) -> Job:
        nonlocal cross_core_handoffs, total_xfer_us
        cross = (run_core != owner)
        xfer = 0.0
        if cross:
            cross_core_handoffs += 1
            xfer = cfg.c_xfer_us * (bsz / MEAN_OPEN_BUF_BYTES)
            total_xfer_us += xfer
        sync = cfg.c_lock_us * 2.0  # take_finish + put_free
        rem = finish_us[idx] + xfer + sync
        return Job("F", idx, rem, rem, owner, bsz, cross)

    def dispatch(t: float) -> None:
        nonlocal next_plan, front, pending_slots, pending_bytes
        nonlocal peak_pending_slots, peak_pending_bytes, total_lock_ops, total_wake_ops
        nonlocal plan_wait_slots

        if is_homo:
            for c in range(p_n):
                if p_active[c] is not None:
                    continue
                total_lock_ops += 1
                if front < n and planned_done[front] is not None:
                    owner, bsz = planned_done[front]  # type: ignore[misc]
                    planned_done[front] = None
                    idx = front
                    front += 1
                    pending_slots -= 1
                    pending_bytes -= bsz
                    p_active[c] = make_finish_job(idx, owner, bsz, c)
                elif can_admit_plan():
                    idx = next_plan
                    next_plan += 1
                    rem = plan_us[idx] + cfg.c_lock_us * 2.0
                    p_active[c] = Job("P", idx, rem, rem, c, buf_bytes[idx], False)
            return

        if cfg.protocol == "sibling_local":
            peel_front()
            # 1. Dispatch Finish siblings: local queue first, then global, then steal!
            for c in range(f_n):
                if f_active[c] is not None:
                    continue
                total_lock_ops += 1
                if emit_local[c]:
                    idx, owner, bsz = emit_local[c].pop(0)
                    f_active[c] = make_finish_job(idx, owner, bsz, c)
                elif emit_global:
                    idx, owner, bsz = emit_global.pop(0)
                    f_active[c] = make_finish_job(idx, owner, bsz, c)
                else:
                    # Steal from busiest local queue
                    best_k = -1
                    best_len = 0
                    for k in range(f_n):
                        if k != c and len(emit_local[k]) >= cfg.steal_threshold and len(emit_local[k]) > best_len:
                            best_len = len(emit_local[k])
                            best_k = k
                    if best_k >= 0:
                        idx, owner, bsz = emit_local[best_k].pop(0)
                        f_active[c] = make_finish_job(idx, owner, bsz, c)
            peel_front()
            # 2. Dispatch Plan workers (elastic: help emit if window full)
            for c in range(p_n):
                if p_active[c] is not None:
                    continue
                total_lock_ops += 1
                if can_admit_plan():
                    idx = next_plan
                    next_plan += 1
                    rem = plan_us[idx] + cfg.c_lock_us * 2.0
                    p_active[c] = Job("P", idx, rem, rem, c, buf_bytes[idx], False)
                elif emit_global:
                    idx, owner, bsz = emit_global.pop(0)
                    p_active[c] = make_finish_job(idx, owner, bsz, c)
                elif c < f_n and emit_local[c]:
                    idx, owner, bsz = emit_local[c].pop(0)
                    p_active[c] = make_finish_job(idx, owner, bsz, c)
                elif front < n and planned_done[front] is not None:
                    owner, bsz = planned_done[front]  # type: ignore[misc]
                    planned_done[front] = None
                    idx = front
                    front += 1
                    pending_slots -= 1
                    pending_bytes -= bsz
                    p_active[c] = make_finish_job(idx, owner, bsz, c)
                elif next_plan < n:
                    plan_wait_slots += 1
            return

        # global_strict or global_elastic
        elastic = cfg.protocol == "global_elastic"
        # First dispatch Finish threads from front
        for c in range(f_n):
            if f_active[c] is not None:
                continue
            if front < n and planned_done[front] is not None:
                total_lock_ops += 1
                owner, bsz = planned_done[front]  # type: ignore[misc]
                planned_done[front] = None
                idx = front
                front += 1
                pending_slots -= 1
                pending_bytes -= bsz
                # In global FIFO, a Finish thread on core c shares core c with Plan_c
                f_active[c] = make_finish_job(idx, owner, bsz, c)
                if cfg.notify_all_herd:
                    waiting_p = sum(1 for k in range(p_n) if p_active[k] is None)
                    waiting_f = sum(1 for k in range(f_n) if f_active[k] is None)
                    total_wake_ops += waiting_p + waiting_f
                else:
                    if pending_slots > 0 and planned_done[front] is not None if front < n else False:
                        total_wake_ops += 1
                    if can_admit_plan():
                        total_wake_ops += 1
        # Then dispatch Plan threads
        for c in range(p_n):
            if p_active[c] is not None:
                continue
            if can_admit_plan():
                total_lock_ops += 1
                idx = next_plan
                next_plan += 1
                rem = plan_us[idx] + cfg.c_lock_us * 2.0
                p_active[c] = Job("P", idx, rem, rem, c, buf_bytes[idx], False)
            elif elastic and front < n and planned_done[front] is not None:
                total_lock_ops += 1
                owner, bsz = planned_done[front]  # type: ignore[misc]
                planned_done[front] = None
                idx = front
                front += 1
                pending_slots -= 1
                pending_bytes -= bsz
                p_active[c] = make_finish_job(idx, owner, bsz, c)
            elif next_plan < n:
                plan_wait_slots += 1

    # Main event loop
    t = 0.0
    dispatch(t)
    # Charge small initial startup wake? No, included in serial_us.
    max_iters = 100_000
    iters = 0
    while iters < max_iters:
        iters += 1
        l3_fac = cur_l3_factor()
        dt = math.inf
        for c in range(p_n):
            rp, rf = core_rates(c, l3_fac)
            jp = p_active[c]
            jf = f_active[c]
            if jp is not None and rp > 0.0:
                dt = min(dt, jp.rem / rp)
            if jf is not None and rf > 0.0:
                dt = min(dt, jf.rem / rf)
        if not math.isfinite(dt):
            break

        # Advance time and account core states
        t += dt
        for c in range(p_n):
            rp, rf = core_rates(c, l3_fac)
            jp = p_active[c]
            jf = f_active[c]
            if jp is not None and jf is not None:
                paired_time += dt
                p_busy_time += dt
                f_busy_time += dt
                weighted_l3_pen += dt * (l3_fac - 1.0)
                plan_work_sum += dt
            elif jp is not None:
                p_solo_time += dt
                p_busy_time += dt
                weighted_l3_pen += dt * (l3_fac - 1.0)
                plan_work_sum += dt
            elif jf is not None:
                f_solo_time += dt
                f_busy_time += dt
            else:
                if next_plan < n:
                    plan_wait_hol_time += dt
            if c < f_n and jf is None:
                finish_idle_time += dt

            if jp is not None:
                jp.rem -= dt * rp
            if jf is not None:
                jf.rem -= dt * rf

        # Complete finished jobs (tolerance 1e-7 us)
        eps = 1e-6
        completed_any = False
        for c in range(p_n):
            jp = p_active[c]
            if jp is not None and jp.rem <= eps:
                p_active[c] = None
                completed_any = True
                total_lock_ops += 1
                if jp.kind == "P":
                    planned_done[jp.idx] = (jp.owner_core, jp.buf_bytes)
                    pending_slots += 1
                    pending_bytes += jp.buf_bytes
                    if pending_slots > peak_pending_slots:
                        peak_pending_slots = pending_slots
                    if pending_bytes > peak_pending_bytes:
                        peak_pending_bytes = pending_bytes
                    if jp.idx == front and not is_homo:
                        total_wake_ops += 1
            jf = f_active[c]
            if jf is not None and jf.rem <= eps:
                f_active[c] = None
                completed_any = True
                total_lock_ops += 1
        assert completed_any, f"stuck at t={t}, front={front}, next={next_plan}"
        dispatch(t)

    assert front == n and all(j is None for j in p_active) and all(j is None for j in f_active), (
        f"incomplete: front={front}/{n}"
    )

    # Charge waiter-wake futex overhead as small serial/contention tax amortized across active cores
    # (conservatively 25% of wakeups happen on critical path of front handoff)
    wake_cost_ms = (total_wake_ops * cfg.c_wake_us) / 1000.0
    pool_wall_ms = (t / 1000.0) * (1.0 + cfg.turbo_extra)
    # Only add futex wake overhead beyond the job-level lock cost already inside jobs
    wake_wall_ms = 0.25 * wake_cost_ms / max(1, min(p_n, f_n if f_n else p_n))
    total_wall_ms = pool_wall_ms + (cfg.serial_us / 1000.0) + wake_wall_ms

    eta_smt = (1.0 / cfg.alpha_p + 1.0 / cfg.alpha_f) - 1.0 if f_n > 0 else 0.0
    # Hypothetical added logical compute (if 100% utilized, zero HoL/xfer/L3/sync/serial)
    hyp_cores = p_n + f_n * eta_smt if f_n > 0 else float(p_n)
    hyp_floor_ms = (I9_BASE_CORE_MS / hyp_cores) * (1.0 + cfg.turbo_extra)
    actual_speedup = I9_BASE_WALL_MS / total_wall_ms
    hyp_speedup = I9_BASE_WALL_MS / (hyp_floor_ms + cfg.serial_us / 1000.0)

    # Non-fungible role-bound ceiling (what 10P + F can actually achieve ignoring HoL/xfer/L3):
    sum_p_ms = sum(plan_us) / 1000.0
    sum_f_ms = sum(finish_us) / 1000.0
    if f_n > 0:
        # At steady state, max(Plan_rate, Finish_rate) with min(P,F) paired cores
        paired_n = min(p_n, f_n)
        solo_p_n = p_n - paired_n
        p_cap = solo_p_n + paired_n / cfg.alpha_p
        f_cap = paired_n / cfg.alpha_f
        role_floor_ms = max(sum_p_ms / p_cap, sum_f_ms / f_cap) * (1.0 + cfg.turbo_extra) + cfg.serial_us / 1000.0
    else:
        role_floor_ms = (sum_p_ms + sum_f_ms) / p_n + cfg.serial_us / 1000.0

    return {
        "protocol": cfg.protocol,
        "P": p_n,
        "F": f_n,
        "T": p_n + f_n,
        "W_slots": cfg.window_slots,
        "W_bytes_mib": round(cfg.window_bytes / (1024 * 1024), 1) if cfg.window_bytes < 10**8 else "inf",
        "alpha_P": cfg.alpha_p,
        "alpha_F": cfg.alpha_f,
        "eta_smt": round(eta_smt, 4),
        "c_xfer_us": cfg.c_xfer_us,
        "l3_lambda": cfg.l3_lambda,
        "turbo_extra": cfg.turbo_extra,
        "pool_wall_ms": round(pool_wall_ms, 2),
        "wake_wall_ms": round(wake_wall_ms, 2),
        "total_wall_ms": round(total_wall_ms, 2),
        "hyp_cores": round(hyp_cores, 3),
        "hyp_floor_ms": round(hyp_floor_ms + cfg.serial_us / 1000.0, 2),
        "role_floor_ms": round(role_floor_ms, 2),
        "actual_speedup": round(actual_speedup, 4),
        "hyp_speedup": round(hyp_speedup, 4),
        "efficiency_gap_pct": round(100.0 * (1.0 - actual_speedup / hyp_speedup), 1),
        "peak_pending_slots": peak_pending_slots,
        "peak_pending_mib": round(peak_pending_bytes / (1024 * 1024), 2),
        "peak_emit_total": peak_emit_total,
        "cross_core_handoffs": cross_core_handoffs,
        "cross_core_pct": round(100.0 * cross_core_handoffs / n, 1),
        "total_xfer_core_ms": round(total_xfer_us / 1000.0, 2),
        "avg_l3_pen_pct": round(100.0 * weighted_l3_pen / max(1e-9, plan_work_sum), 2),
        "lock_ops": total_lock_ops,
        "wake_ops": total_wake_ops,
        "p_busy_cores": round(p_busy_time / t, 2),
        "f_busy_cores": round(f_busy_time / t, 2),
        "paired_core_frac": round(paired_time / max(1e-9, p_n * t), 2),
        "plan_wait_hol_core_ms": round(plan_wait_hol_time / 1000.0, 2),
        "finish_idle_core_ms": round(finish_idle_time / 1000.0, 2),
    }


def main() -> None:
    blocks = load_x4_blocks(use_deq=True)
    blocks_m4 = load_x4_blocks(use_deq=False)

    scenarios = {
        "A_700_509": (700.0, 509.2),
        "B_800_409": (800.0, 409.2),
        "C_920_289": (920.0, 289.2),
    }

    results: dict = {"scenarios": {}}

    # 1. Calibration check: homo_10
    print("=== 1. Calibration: homo_10 (shipped 10W baseline, measured i9 = 125.77 ms) ===")
    calib = {}
    for sname, (pc, fc) in scenarios.items():
        p_us, f_us, bsz = scale_scenario(blocks, pc, fc)
        r = simulate(p_us, f_us, bsz, SimCfg("homo", 10, 0, 40, c_xfer_us=15.0, l3_lambda=0.0))
        calib[sname] = r
        print(f"  {sname}: total={r['total_wall_ms']:.2f} ms (pool={r['pool_wall_ms']:.2f}), "
              f"cross={r['cross_core_pct']:.1f}%, xfer={r['total_xfer_core_ms']:.1f} core-ms, "
              f"peak_pend={r['peak_pending_slots']} ({r['peak_pending_mib']:.2f} MiB)")
    results["calibration_homo10"] = calib

    # 2. Protocol & F sweep at central contention point (alpha_P=1.20, alpha_F=1.35 -> eta_smt=0.574)
    print("\n=== 2. Protocol & F sweep (Scenario B 800P/409F, alpha_P=1.20, alpha_F=1.35, eta_smt=0.574) ===")
    p_us, f_us, bsz = scale_scenario(blocks, *scenarios["B_800_409"])
    proto_sweep = []
    for proto in ["global_strict", "global_elastic", "sibling_local"]:
        for f_n in [4, 6, 8, 10]:
            r = simulate(p_us, f_us, bsz, SimCfg(
                proto, 10, f_n, window_slots=40, alpha_p=1.20, alpha_f=1.35,
                c_xfer_us=15.0, l3_lambda=0.04, notify_all_herd=(proto == "global_strict"),
            ))
            proto_sweep.append(r)
            print(f"  {proto:15s} 10P+{f_n:2d}F: wall={r['total_wall_ms']:6.2f}ms (hyp={r['hyp_floor_ms']:6.2f}ms, gap={r['efficiency_gap_pct']:4.1f}%) "
                  f"cross={r['cross_core_pct']:5.1f}% xfer={r['total_xfer_core_ms']:5.1f}cm "
                  f"l3={r['avg_l3_pen_pct']:4.2f}% peak={r['peak_pending_slots']:2d}({r['peak_pending_mib']:5.2f}MiB) "
                  f"wakes={r['wake_ops']:5d} wake_ms={r['wake_wall_ms']:.2f}")
    results["protocol_f_sweep_B"] = proto_sweep

    # 3. Window slot & byte-budget backpressure sweep (10P+6F & 10P+10F sibling_local, Scenario B)
    print("\n=== 3. Backpressure Sweep (window_slots & window_bytes, Scenario B, alpha_P=1.20, alpha_F=1.35, l3_lambda=0.08) ===")
    bp_sweep = []
    for proto, f_n in [("global_elastic", 6), ("sibling_local", 10)]:
        for ws in [8, 12, 16, 20, 24, 32, 40]:
            r = simulate(p_us, f_us, bsz, SimCfg(
                proto, 10, f_n, window_slots=ws, alpha_p=1.20, alpha_f=1.35,
                c_xfer_us=15.0, l3_lambda=0.08,
            ))
            bp_sweep.append(r)
            print(f"  {proto:14s} F={f_n:2d} W={ws:2d}s: wall={r['total_wall_ms']:6.2f}ms peak={r['peak_pending_slots']:2d}({r['peak_pending_mib']:5.2f}MiB) "
                  f"hol={r['plan_wait_hol_core_ms']:5.1f}cm l3={r['avg_l3_pen_pct']:4.2f}% cross={r['cross_core_pct']:4.1f}%")
        for wb_mib in [3, 4, 6, 8, 12]:
            r = simulate(p_us, f_us, bsz, SimCfg(
                proto, 10, f_n, window_slots=40, window_bytes=wb_mib * 1024 * 1024,
                alpha_p=1.20, alpha_f=1.35, c_xfer_us=15.0, l3_lambda=0.08,
            ))
            bp_sweep.append(r)
            print(f"  {proto:14s} F={f_n:2d} B={wb_mib:2d}M: wall={r['total_wall_ms']:6.2f}ms peak={r['peak_pending_slots']:2d}({r['peak_pending_mib']:5.2f}MiB) "
                  f"hol={r['plan_wait_hol_core_ms']:5.1f}cm l3={r['avg_l3_pen_pct']:4.2f}% cross={r['cross_core_pct']:4.1f}%")
    results["backpressure_sweep_B"] = bp_sweep

    # 3b. Steal threshold sweep for sibling_local 10P+10F (Scenario B, W=40, B=4MiB)
    print("\n=== 3b. Sibling-Local Steal Threshold Sweep (10P+10F, W=40, B=4MiB, aP=1.20, aF=1.35, c_xfer=15us) ===")
    steal_sweep = []
    for sth in [1, 2, 3, 4, 99]:
        r = simulate(p_us, f_us, bsz, SimCfg(
            "sibling_local", 10, 10, window_slots=40, window_bytes=4 * 1024 * 1024,
            alpha_p=1.20, alpha_f=1.35, c_xfer_us=15.0, l3_lambda=0.04, steal_threshold=sth,
        ))
        steal_sweep.append({"steal_threshold": sth, **r})
        lbl = "no_steal" if sth == 99 else f"thr={sth}"
        print(f"  {lbl:8s}: wall={r['total_wall_ms']:6.2f}ms  cross={r['cross_core_pct']:5.1f}%  "
              f"xfer={r['total_xfer_core_ms']:4.1f}cm  peak={r['peak_pending_slots']:2d}({r['peak_pending_mib']:4.2f}MiB)  "
              f"emit_pk={r['peak_emit_total']:2d}  hol={r['plan_wait_hol_core_ms']:4.1f}cm")
    results["steal_threshold_sweep_B"] = steal_sweep

    # 4. Asymmetric (alpha_P, alpha_F) grid across Scenarios A, B, C
    # Byte-bounded W=40, B=4MiB avoids artificial tiny-block slot starvation.
    print("\n=== 4. Asymmetric SMT (alpha_P, alpha_F) Wall Grid (W=40, B=4MiB, c_xfer=15us, l3_lambda=0.04) ===")
    alphas_p = [1.05, 1.15, 1.25, 1.35, 1.45, 1.60]
    alphas_f = [1.05, 1.25, 1.45, 1.65, 1.85, 2.20]
    grid_rows = []
    for sname, (pc, fc) in scenarios.items():
        p_us, f_us, bsz = scale_scenario(blocks, pc, fc)
        print(f"\n  Scenario {sname}:")
        print(f"    global_elastic 10P+6F  (rows=alpha_P, cols=alpha_F={alphas_f}):")
        for ap in alphas_p:
            row_vals = []
            for af in alphas_f:
                r = simulate(p_us, f_us, bsz, SimCfg(
                    "global_elastic", 10, 6, window_slots=40, window_bytes=4 * 1024 * 1024,
                    alpha_p=ap, alpha_f=af, c_xfer_us=15.0, l3_lambda=0.04,
                ))
                row_vals.append(r["total_wall_ms"])
                grid_rows.append({"scenario": sname, **r})
            print(f"      aP={ap:.2f}: " + "  ".join(f"{v:6.1f}" for v in row_vals))
        print(f"    sibling_local 10P+10F (thr=2)  (rows=alpha_P, cols=alpha_F={alphas_f}):")
        for ap in alphas_p:
            row_vals = []
            for af in alphas_f:
                r = simulate(p_us, f_us, bsz, SimCfg(
                    "sibling_local", 10, 10, window_slots=40, window_bytes=4 * 1024 * 1024,
                    alpha_p=ap, alpha_f=af, c_xfer_us=15.0, l3_lambda=0.04, steal_threshold=2,
                ))
                row_vals.append(r["total_wall_ms"])
                grid_rows.append({"scenario": sname, **r})
            print(f"      aP={ap:.2f}: " + "  ".join(f"{v:6.1f}" for v in row_vals))
    results["alpha_grid"] = grid_rows

    # 5. Break-even / falsifier eta_smt curve (symmetric alpha_P = alpha_F = alpha, W=40, B=4MiB)
    print("\n=== 5. Falsifier Curve: Symmetric alpha_P = alpha_F = alpha (W=40, B=4MiB, c_xfer=15us, l3_lambda=0.04) ===")
    sym_rows = []
    for sname, (pc, fc) in scenarios.items():
        p_us, f_us, bsz = scale_scenario(blocks, pc, fc)
        print(f"  {sname}:")
        for a in [1.10, 1.20, 1.30, 1.40, 1.50, 1.60, 1.70, 1.80, 1.90, 2.00]:
            eta = 2.0 / a - 1.0
            rg = simulate(p_us, f_us, bsz, SimCfg("global_elastic", 10, 6, 40, 4*1024*1024, a, a, 15.0, 0.04))
            rs6 = simulate(p_us, f_us, bsz, SimCfg("sibling_local", 10, 6, 40, 4*1024*1024, a, a, 15.0, 0.04, steal_threshold=2))
            rs = simulate(p_us, f_us, bsz, SimCfg("sibling_local", 10, 10, 40, 4*1024*1024, a, a, 15.0, 0.04, steal_threshold=2))
            sym_rows.append({"scenario": sname, "alpha": a, "eta_smt": round(eta, 4),
                             "ge_6F": rg["total_wall_ms"], "sl_6F": rs6["total_wall_ms"], "sl_10F": rs["total_wall_ms"]})
            print(f"    alpha={a:.2f} (eta={eta:+.3f}): ge_6F={rg['total_wall_ms']:6.2f}  sl_6F={rs6['total_wall_ms']:6.2f}  sl_10F={rs['total_wall_ms']:6.2f}")
    results["symmetric_falsifier"] = sym_rows

    # 6. Overhead sensitivity (Scenario B, W=40, B=4MiB, aP=1.25, aF=1.50, eta=0.467)
    print("\n=== 6. Overhead Sensitivity (Scenario B, W=40, B=4MiB, aP=1.25, aF=1.50, eta=0.467) ===")
    p_us, f_us, bsz = scale_scenario(blocks, *scenarios["B_800_409"])
    p_m4, f_m4, b_m4 = scale_scenario(blocks_m4, *scenarios["B_800_409"])
    sens = []
    for label, cx, l3l, tb, use_m4 in [
        ("baseline_priced", 15.0, 0.04, 0.00, False),
        ("zero_xfer_free",  0.0,  0.00, 0.00, False),
        ("high_xfer_25us",  25.0, 0.04, 0.00, False),
        ("high_l3_0.08",    15.0, 0.08, 0.00, False),
        ("turbo_+2pct",     15.0, 0.04, 0.02, False),
        ("turbo_+4pct",     15.0, 0.04, 0.04, False),
        ("heavy_tail_min4", 15.0, 0.04, 0.00, True),
    ]:
        px, fx, bx = (p_m4, f_m4, b_m4) if use_m4 else (p_us, f_us, bsz)
        rg = simulate(px, fx, bx, SimCfg("global_elastic", 10, 6, 40, 4*1024*1024, 1.25, 1.50, cx, l3l, turbo_extra=tb))
        rs = simulate(px, fx, bx, SimCfg("sibling_local", 10, 10, 40, 4*1024*1024, 1.25, 1.50, cx, l3l, turbo_extra=tb, steal_threshold=2))
        sens.append({"case": label, "ge_6F_ms": rg["total_wall_ms"], "sl_10F_ms": rs["total_wall_ms"],
                     "delta_sl_vs_ge_ms": round(rs["total_wall_ms"] - rg["total_wall_ms"], 2),
                     "ge_cross_pct": rg["cross_core_pct"], "sl_cross_pct": rs["cross_core_pct"]})
        print(f"  {label:16s}: ge_6F={rg['total_wall_ms']:6.2f}ms ({rg['cross_core_pct']:4.1f}% xfer)  "
              f"sl_10F={rs['total_wall_ms']:6.2f}ms ({rs['cross_core_pct']:4.1f}% xfer)  "
              f"diff={rs['total_wall_ms']-rg['total_wall_ms']:+5.2f}ms")
    results["sensitivity_B"] = sens

    OUT_PATH.write_text(json.dumps(results, indent=2) + "\n")
    print(f"\nWrote {OUT_PATH}")


if __name__ == "__main__":
    main()
