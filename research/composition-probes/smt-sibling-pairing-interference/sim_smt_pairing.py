#!/usr/bin/env python3
"""Event-driven per-physical-core-pair simulator for 10P + F (F=2..10) Finish-only SMT helpers.

Distinguishes hypothetical extra SMT compute from actual wall-clock speedup on a
10C/20T Comet Lake topology (256 KiB shared L1/L2 per physical core pair, 20 MiB L3).

All per-block Plan, Finish, prog_heap, tape, pre_cap, and out_bytes come from the
clean min-of-4-copies extraction of `wd-x4-blocks.csv` (0d055ac5), calibrated to
fresh v0.5.38 i9-10900K hardware counters (`run-20261226T191212Z`: 127.09 ms median,
user=961.2 ms, sys=255.6 ms, 219,041 minflt, IPC=1.69, stall_mem=24.3%).

Does NOT duplicate `direct-plan-finish-split` (uniform global alpha_smt) or
`smt-finish-backpressure` (byte-cap/free-list recycling protocol). Focuses on:
  - Per-core-pair placement topology (unpinned CFS vs role-pinned vs sibling-paired)
  - Dynamic per-instant SMT contention (idle sibling = 1.00x; Plan+Finish = alpha_pf/beta_fp;
    accidental Plan+Plan = alpha_pp)
  - Same-core L2 spill vs cross-core L2->L3->L2 Program+tape transfer
  - Tiny non-program block inline execution vs sibling handover (45.9% of block indices)
  - Ordered-offset readiness, tail idle, extra compute, and falsification boundaries
"""

from __future__ import annotations

import argparse
import csv
import heapq
import json
import math
import random
import statistics
import subprocess
from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple

L2_BYTES = 256 * 1024
BASE_REF_COMMIT = "0d055ac5798d815749a3bc34a2e9dde37f2a84e8"
BASE_CSV_PATH = "research/composition-probes/direct-plan-finish-split/results/wd-x4-blocks.csv"

# Fresh v0.5.38 i9-10900K hardware anchor (run-20261226T191212Z, n=96 default x4 10T)
I9_V0538_CALL_MS = 127.09
I9_V0538_USER_MS = 961.2
I9_V0538_SYS_MS = 255.6
I9_V0538_TOTAL_CORE_MS = I9_V0538_USER_MS + I9_V0538_SYS_MS  # 1216.8 ms
I9_V0538_MAGIC_SCAN_WALL_MS = 2.40  # ~23.9 core-ms / 10 cores (stage-counters-i9)
I9_V0538_TEARDOWN_WALL_MS = 2.45    # residual (127.09 - 121.68 - ~0.5 tail - ~2.4 scan)


@dataclass(frozen=True)
class Block:
    idx: int
    is_program: bool
    out_bytes: int
    plan_ms: float
    finish_ms: float
    prog_heap_bytes: int
    tape_bytes: int
    pre_cap_bytes: int

    @property
    def live_buf_bytes(self) -> int:
        return self.prog_heap_bytes + self.tape_bytes


@dataclass(frozen=True)
class SimParams:
    p_workers: int = 10
    f_workers: int = 6
    phys_cores: int = 10
    window: int = 40
    topology: str = "T2_sibling_paired"  # base_homo, T0_unpinned, T1_role_pinned, T2_sibling_paired, T3_sibling_inline_tiny, T4_role_inline_tiny
    elastic: bool = True
    alpha_pf: float = 1.25       # Plan slowdown factor when Finish sibling is active on same core
    beta_fp: float = 1.25        # Finish slowdown factor when Plan sibling is active on same core
    alpha_pp: float = 1.65       # Plan slowdown factor when another Plan is active on same core (T0)
    alpha_ff: float = 1.35       # Finish slowdown factor when another Finish is active on same core (T0)
    c_xfer_us_per_343k: float = 45.0   # cross-core L2->L3->L2 transfer+coherence per mean Open block
    c_l2_spill_us_per_343k: float = 12.0  # same-core L2 spill (>256 KiB) charge per mean Open-sized spill
    c_sync_us: float = 4.0       # mutex + condvar/futex handover cost per block handed to Finish
    c_sync_inline_us: float = 0.5 # mutex cost when Finish executes inline on Plan worker
    # Kernel mmap_lock / buddy contention multiplier when >1 Finish thread faults simultaneously
    fault_contention_per_f: float = 0.0
    # Optional fraction of Finish that is kernel first-touch (for pricing fault contention)
    finish_sys_frac: float = 0.50
    seed: int = 42
    # Fixed serial/scan + teardown residual outside core worker loop (ms)
    fixed_wall_ms: float = 0.0
    # Static unpinned CFS mapping override (core per worker)
    worker_cores: Optional[Tuple[int, ...]] = None
    # Finish worker preferred physical cores (for paired modes)
    finish_cores: Optional[Tuple[int, ...]] = None
    # Stage-aware SMT weighting (optional: scales extra overhead on BE-heavy stages)
    stage_aware_be_bonus: float = 0.0
    # True: window bounds total in-flight (next - done_count < window).
    # False: window bounds only unassigned pending (next - front < window).
    bound_assigned: bool = True


def load_clean_blocks(csv_text: str) -> List[Block]:
    rows = list(csv.DictReader(csv_text.splitlines()))
    n_x1 = len(rows) // 4
    assert len(rows) == 4 * n_x1, f"expected 4 copies, got {len(rows)}"
    clean = []
    for i in range(n_x1):
        copies = [rows[i + k * n_x1] for k in range(4)]
        r0 = copies[0]
        clean.append({
            "is_program": int(r0["is_program"]) == 1,
            "out_bytes": int(r0["out_bytes"]),
            "plan_ns": min(int(c["plan_ns"]) for c in copies),
            "finish_warm_ns": min(int(c["finish_warm_ns"]) for c in copies),
            "finish_fresh_ns": min(int(c["finish_fresh_ns"]) for c in copies),
            "prog_heap_bytes": int(r0["prog_heap_bytes"]),
            "tape_bytes": int(r0["tape_bytes"]),
            "pre_cap_bytes": int(r0["pre_cap"]),
        })
    # Expand back to 4 copies (1,724 blocks) preserving exact block order of wikidata-x4
    out: List[Block] = []
    idx = 0
    for _ in range(4):
        for r in clean:
            out.append(Block(
                idx=idx,
                is_program=r["is_program"],
                out_bytes=r["out_bytes"],
                plan_ms=r["plan_ns"] / 1e6,
                finish_ms=r["finish_fresh_ns"] / 1e6,
                prog_heap_bytes=r["prog_heap_bytes"],
                tape_bytes=r["tape_bytes"],
                pre_cap_bytes=r["pre_cap_bytes"],
            ))
            idx += 1
    return out


def scale_blocks(blocks: List[Block], target_plan_ms: float, target_finish_ms: float) -> List[Block]:
    sp = sum(b.plan_ms for b in blocks)
    sf = sum(b.finish_ms for b in blocks)
    kp = target_plan_ms / sp
    kf = target_finish_ms / sf
    return [
        Block(
            idx=b.idx,
            is_program=b.is_program,
            out_bytes=b.out_bytes,
            plan_ms=b.plan_ms * kp,
            finish_ms=b.finish_ms * kf,
            prog_heap_bytes=b.prog_heap_bytes,
            tape_bytes=b.tape_bytes,
            pre_cap_bytes=b.pre_cap_bytes,
        )
        for b in blocks
    ]


def build_core_mapping(params: SimParams) -> Tuple[List[int], List[int], List[int]]:
    """Return (plan_cores, finish_cores, finish_preferred_plan_owner)."""
    p_n = params.p_workers
    f_n = params.f_workers
    c_n = params.phys_cores
    if params.topology == "base_homo":
        return list(range(p_n)), [], []
    if params.topology == "T0_unpinned":
        rng = random.Random(params.seed)
        # Model Linux CFS picking from 2*c_n logical CPUs without knowing Plan vs Finish roles.
        # On a 10C/20T machine, there are 2 slots per physical core.
        slots = [c for c in range(c_n) for _ in range(2)]
        rng.shuffle(slots)
        picked = slots[: p_n + f_n]
        p_cores = picked[:p_n]
        f_cores = picked[p_n:]
        # No intentional pairing
        return p_cores, f_cores, [-1] * f_n
    if params.topology in ("T1_role_pinned", "T4_role_inline_tiny"):
        p_cores = [i % c_n for i in range(p_n)]
        f_cores = [i % c_n for i in range(f_n)]
        return p_cores, f_cores, [-1] * f_n
    if params.topology in ("T2_sibling_paired", "T3_sibling_inline_tiny"):
        p_cores = [i % c_n for i in range(p_n)]
        # Pair finish worker j on sibling of plan worker j (first f_n physical cores)
        f_cores = [j % c_n for j in range(f_n)]
        pref = [j if j < p_n else -1 for j in range(f_n)]
        return p_cores, f_cores, pref
    raise ValueError(f"unknown topology: {params.topology}")


def simulate(blocks: List[Block], params: SimParams) -> Dict[str, float]:
    """Exact event-driven continuous-time replay with dynamic per-core-pair slowdown.

    Whenever any worker starts or finishes a job, we advance simulation clock `t` to the
    next completion event, deducting `dt / slowdown(core, role)` from remaining work of every
    currently running job. This captures true instantaneous SMT contention:
      - A Plan worker whose Finish sibling is parked runs at 1.00x!
      - A Plan worker whose Finish sibling is busy runs at alpha_pf!
      - Two co-located Plan workers (unpinned T0) run at alpha_pp!
      - Kernel page-fault contention applies only when multiple Finish workers are active!
    """
    n = len(blocks)
    p_n = params.p_workers
    f_n = params.f_workers if params.topology != "base_homo" else 0
    inline_tiny = params.topology in ("T3_sibling_inline_tiny", "T4_role_inline_tiny")
    p_cores, f_cores, f_pref = build_core_mapping(params)

    # Per-worker state: None or [kind, block_idx, remaining_base_ms, plan_owner, extra_ms_total, is_cross_core, is_inline]
    plan_job: List[Optional[List]] = [None] * p_n
    fin_job: List[Optional[List]] = [None] * f_n

    # Tracking
    next_idx = 0
    front = 0  # offset-assignment cursor (strictly ordered 0..n)
    planned_owner: List[int] = [-1] * n
    planned_done: List[bool] = [False] * n
    inline_completed: List[bool] = [False] * n
    done_mask: List[bool] = [False] * n
    assigned_q: List[int] = []  # block indices whose dst offset is assigned and waiting for Finish
    pending_count = 0
    pending_bytes = 0
    pending_pre_cap = 0
    peak_pending_blocks = 0
    peak_pending_bytes = 0
    peak_pre_cap_bytes = 0
    peak_assigned_q = 0

    same_core_finishes = 0
    cross_core_finishes = 0
    inline_tiny_finishes = 0
    inline_elastic_finishes = 0
    open_same_core = 0
    open_cross_core = 0
    total_xfer_ms = 0.0
    total_l2_spill_ms = 0.0
    total_sync_ms = 0.0
    total_base_plan_ms = sum(b.plan_ms for b in blocks)
    total_base_fin_ms = sum(b.finish_ms for b in blocks)
    plan_busy_ms = 0.0
    fin_busy_ms = 0.0
    plan_solo_ms = 0.0
    plan_pf_ms = 0.0
    plan_pp_ms = 0.0
    fin_solo_ms = 0.0
    fin_fp_ms = 0.0
    fin_ff_ms = 0.0
    plan_eff_work_ms = 0.0  # actual wall-core-ms spent by Plan (base + slowdown + sync)
    fin_eff_work_ms = 0.0   # actual wall-core-ms spent by Finish (base + slowdown + xfer + l2 + sync)
    p_worker_busy_ms = [0.0] * p_n
    f_worker_busy_ms = [0.0] * f_n
    co_located_pp_time = 0.0
    co_located_pf_time = 0.0
    mean_open_bytes = 342.7 * 1024.0
    done_count = 0

    def core_slowdown_table() -> Tuple[List[float], List[float], float]:
        # Count active Plan and Finish jobs per physical core
        pc = [0] * params.phys_cores
        fc = [0] * params.phys_cores
        for w in range(p_n):
            j = plan_job[w]
            if j is not None:
                if j[0] == "plan":
                    pc[p_cores[w]] += 1
                else:
                    fc[p_cores[w]] += 1
        for w in range(f_n):
            if fin_job[w] is not None:
                fc[f_cores[w]] += 1
        active_f_total = sum(fc)
        fault_mult = 1.0 + params.fault_contention_per_f * max(0, active_f_total - 1)
        p_slow = [1.0] * p_n
        for w in range(p_n):
            j = plan_job[w]
            if j is None:
                continue
            c = p_cores[w]
            if j[0] == "plan":
                other_p = pc[c] - 1
                other_f = fc[c]
                if other_p > 0:
                    s = params.alpha_pp
                elif other_f > 0:
                    s = params.alpha_pf
                else:
                    s = 1.0
                p_slow[w] = s
            else:
                other_p = pc[c]
                other_f = fc[c] - 1
                if other_p > 0:
                    s = params.beta_fp
                elif other_f > 0:
                    s = params.alpha_ff
                else:
                    s = 1.0
                # Apply fault contention on kernel portion of Finish
                p_slow[w] = s * (1.0 - params.finish_sys_frac + params.finish_sys_frac * fault_mult)
        f_slow = [1.0] * f_n
        for w in range(f_n):
            if fin_job[w] is None:
                continue
            c = f_cores[w]
            other_p = pc[c]
            other_f = fc[c] - 1
            if other_p > 0:
                s = params.beta_fp
            elif other_f > 0:
                s = params.alpha_ff
            else:
                s = 1.0
            f_slow[w] = s * (1.0 - params.finish_sys_frac + params.finish_sys_frac * fault_mult)
        return p_slow, f_slow, fault_mult

    def job_finish_overhead(b: Block, plan_core: int, fin_core: int, is_inline: bool) -> Tuple[float, bool]:
        nonlocal total_xfer_ms, total_l2_spill_ms, total_sync_ms
        cross = (plan_core != fin_core)
        xfer = 0.0
        l2_spill = 0.0
        if b.is_program:
            if cross:
                xfer = (params.c_xfer_us_per_343k / 1000.0) * (b.live_buf_bytes / mean_open_bytes)
            else:
                # Honest L2 capacity spill charge even when paired on same core!
                spill_bytes = max(0, b.live_buf_bytes - L2_BYTES)
                l2_spill = (params.c_l2_spill_us_per_343k / 1000.0) * (spill_bytes / mean_open_bytes)
        sync = (params.c_sync_inline_us if is_inline else params.c_sync_us) / 1000.0
        total_xfer_ms += xfer
        total_l2_spill_ms += l2_spill
        total_sync_ms += sync
        return xfer + l2_spill + sync, cross

    def advance_front() -> None:
        nonlocal front, peak_assigned_q
        while front < n and planned_done[front]:
            if not inline_completed[front]:
                assigned_q.append(front)
                if len(assigned_q) > peak_assigned_q:
                    peak_assigned_q = len(assigned_q)
            front += 1

    def can_admit_plan() -> bool:
        if next_idx >= n:
            return False
        if params.bound_assigned:
            return (next_idx - done_count) < params.window
        return (next_idx - front) < params.window

    def pick_assigned_for_finish(f_w: int) -> Optional[int]:
        if not assigned_q:
            return None
        pref_owner = f_pref[f_w]
        if pref_owner >= 0:
            for pos, bi in enumerate(assigned_q):
                if planned_owner[bi] == pref_owner:
                    return assigned_q.pop(pos)
        return assigned_q.pop(0)

    def start_ready_jobs() -> None:
        nonlocal next_idx
        nonlocal same_core_finishes, cross_core_finishes, inline_elastic_finishes
        nonlocal open_same_core, open_cross_core

        if params.topology == "base_homo":
            # Shipped contiguous.rs: Finish takes precedence over Plan!
            for w in range(p_n):
                if plan_job[w] is not None:
                    continue
                if assigned_q:
                    bi = assigned_q.pop(0)
                    b = blocks[bi]
                    owner = planned_owner[bi]
                    ov, cross = job_finish_overhead(b, p_cores[owner], p_cores[w], owner == w)
                    if cross:
                        cross_core_finishes += 1
                        if b.is_program:
                            open_cross_core += 1
                    else:
                        same_core_finishes += 1
                        if b.is_program:
                            open_same_core += 1
                    plan_job[w] = ["finish", bi, b.finish_ms + ov, owner]
                elif can_admit_plan():
                    bi = next_idx
                    next_idx += 1
                    plan_job[w] = ["plan", bi, blocks[bi].plan_ms, w]
            return

        # Split modes: first schedule idle Finish helpers
        for fw in range(f_n):
            if fin_job[fw] is not None:
                continue
            bi = pick_assigned_for_finish(fw)
            if bi is None:
                break
            b = blocks[bi]
            owner = planned_owner[bi]
            ov, cross = job_finish_overhead(b, p_cores[owner], f_cores[fw], False)
            if cross:
                cross_core_finishes += 1
                if b.is_program:
                    open_cross_core += 1
            else:
                same_core_finishes += 1
                if b.is_program:
                    open_same_core += 1
            fin_job[fw] = ["finish", bi, b.finish_ms + ov, owner]

        # Next schedule idle Plan workers
        for pw in range(p_n):
            if plan_job[pw] is not None:
                continue
            if can_admit_plan():
                bi = next_idx
                next_idx += 1
                plan_job[pw] = ["plan", bi, blocks[bi].plan_ms, pw]
            elif params.elastic and assigned_q:
                bi = assigned_q.pop(0)
                b = blocks[bi]
                owner = planned_owner[bi]
                ov, cross = job_finish_overhead(b, p_cores[owner], p_cores[pw], owner == pw)
                inline_elastic_finishes += 1
                if cross:
                    cross_core_finishes += 1
                    if b.is_program:
                        open_cross_core += 1
                else:
                    same_core_finishes += 1
                    if b.is_program:
                        open_same_core += 1
                plan_job[pw] = ["finish", bi, b.finish_ms + ov, owner]

    def record_peak() -> None:
        nonlocal peak_pending_blocks, peak_pending_bytes, peak_pre_cap_bytes
        if pending_count > peak_pending_blocks:
            peak_pending_blocks = pending_count
        if pending_bytes > peak_pending_bytes:
            peak_pending_bytes = pending_bytes
        if pending_pre_cap > peak_pre_cap_bytes:
            peak_pre_cap_bytes = pending_pre_cap

    t = 0.0
    while done_count < n:
        start_ready_jobs()
        p_slow, f_slow, _ = core_slowdown_table()

        # Find next completion time
        dt_min = float("inf")
        for w in range(p_n):
            j = plan_job[w]
            if j is not None:
                dt = j[2] * p_slow[w]
                if dt < dt_min:
                    dt_min = dt
        for w in range(f_n):
            j = fin_job[w]
            if j is not None:
                dt = j[2] * f_slow[w]
                if dt < dt_min:
                    dt_min = dt
        assert math.isfinite(dt_min) and dt_min >= 0.0, f"deadlock at t={t}, front={front}, next={next_idx}, done={done_count}"

        # Track per-core occupancy statistics during dt_min
        pc = [0] * params.phys_cores
        fc = [0] * params.phys_cores
        for w in range(p_n):
            j = plan_job[w]
            if j is not None:
                if j[0] == "plan":
                    pc[p_cores[w]] += 1
                else:
                    fc[p_cores[w]] += 1
        for w in range(f_n):
            if fin_job[w] is not None:
                fc[f_cores[w]] += 1
        for c in range(params.phys_cores):
            if pc[c] >= 2:
                co_located_pp_time += dt_min
            if pc[c] >= 1 and fc[c] >= 1:
                co_located_pf_time += dt_min

        # Advance remaining work & accumulate busy stats
        t += dt_min
        for w in range(p_n):
            j = plan_job[w]
            if j is None:
                continue
            p_worker_busy_ms[w] += dt_min
            c = p_cores[w]
            if j[0] == "plan":
                plan_busy_ms += dt_min
                plan_eff_work_ms += dt_min
                if pc[c] >= 2:
                    plan_pp_ms += dt_min
                elif fc[c] >= 1:
                    plan_pf_ms += dt_min
                else:
                    plan_solo_ms += dt_min
            else:
                fin_busy_ms += dt_min
                fin_eff_work_ms += dt_min
                if pc[c] >= 1:
                    fin_fp_ms += dt_min
                elif fc[c] >= 2:
                    fin_ff_ms += dt_min
                else:
                    fin_solo_ms += dt_min
            j[2] -= dt_min / p_slow[w]
        for w in range(f_n):
            j = fin_job[w]
            if j is None:
                continue
            f_worker_busy_ms[w] += dt_min
            fin_busy_ms += dt_min
            fin_eff_work_ms += dt_min
            c = f_cores[w]
            if pc[c] >= 1:
                fin_fp_ms += dt_min
            elif fc[c] >= 2:
                fin_ff_ms += dt_min
            else:
                fin_solo_ms += dt_min
            j[2] -= dt_min / f_slow[w]

        # Complete finished jobs (tolerance 1e-9 ms)
        eps = 1e-9
        for w in range(p_n):
            j = plan_job[w]
            if j is not None and j[2] <= eps:
                kind, bi = j[0], j[1]
                b = blocks[bi]
                plan_job[w] = None
                if kind == "plan":
                    if inline_tiny and not b.is_program:
                        # Execute tiny Finish immediately inline on producing Plan worker
                        # (no sibling wakeup/handover; still enforces full plan.len + full CRC).
                        sync_inline = params.c_sync_inline_us / 1000.0
                        total_sync_ms += sync_inline
                        inline_tiny_finishes += 1
                        same_core_finishes += 1
                        planned_owner[bi] = w
                        pending_count += 1
                        pending_bytes += b.live_buf_bytes
                        pending_pre_cap += b.pre_cap_bytes
                        record_peak()
                        plan_job[w] = ["finish", bi, b.finish_ms + sync_inline, w]
                    else:
                        planned_owner[bi] = w
                        planned_done[bi] = True
                        pending_count += 1
                        pending_bytes += b.live_buf_bytes
                        pending_pre_cap += b.pre_cap_bytes
                        record_peak()
                        advance_front()
                else:
                    assert not done_mask[bi], f"double finish for block {bi}"
                    done_mask[bi] = True
                    if inline_tiny and not b.is_program:
                        inline_completed[bi] = True
                        planned_done[bi] = True
                        advance_front()
                    pending_count -= 1
                    pending_bytes -= b.live_buf_bytes
                    pending_pre_cap -= b.pre_cap_bytes
                    done_count += 1

        for w in range(f_n):
            j = fin_job[w]
            if j is not None and j[2] <= eps:
                bi = j[1]
                b = blocks[bi]
                fin_job[w] = None
                assert not done_mask[bi], f"double finish for block {bi}"
                done_mask[bi] = True
                pending_count -= 1
                pending_bytes -= b.live_buf_bytes
                pending_pre_cap -= b.pre_cap_bytes
                done_count += 1

    # Strict conservation invariants
    assert all(done_mask), "missing finished blocks"
    assert next_idx == n and front == n and not assigned_q and pending_count == 0
    assert same_core_finishes + cross_core_finishes == n, f"{same_core_finishes}+{cross_core_finishes}!={n}"
    assert plan_eff_work_ms + 1e-3 >= total_base_plan_ms, f"plan_eff={plan_eff_work_ms} < base={total_base_plan_ms}"
    assert fin_eff_work_ms + 1e-3 >= total_base_fin_ms, f"fin_eff={fin_eff_work_ms} < base={total_base_fin_ms}"

    wall_ms = t + params.fixed_wall_ms
    total_eff_core_ms = plan_eff_work_ms + fin_eff_work_ms
    base_core_ms = total_base_plan_ms + total_base_fin_ms
    extra_compute_ms = total_eff_core_ms - base_core_ms
    total_thread_slots_ms = t * (p_n + f_n)
    phys_core_slots_ms = t * params.phys_cores
    open_handovers = open_same_core + open_cross_core
    e_pair = (1.0 / params.alpha_pf) + (1.0 / params.beta_fp)

    return {
        "topology": params.topology,
        "P": p_n,
        "F": f_n,
        "window": params.window,
        "wall_ms": wall_ms,
        "worker_wall_ms": t,
        "base_core_ms": base_core_ms,
        "eff_core_ms": total_eff_core_ms,
        "extra_compute_ms": extra_compute_ms,
        "extra_compute_pct": 100.0 * extra_compute_ms / base_core_ms,
        "plan_eff_ms": plan_eff_work_ms,
        "fin_eff_ms": fin_eff_work_ms,
        "plan_solo_frac": plan_solo_ms / max(1e-9, plan_busy_ms),
        "plan_pf_frac": plan_pf_ms / max(1e-9, plan_busy_ms),
        "plan_pp_frac": plan_pp_ms / max(1e-9, plan_busy_ms),
        "fin_solo_frac": fin_solo_ms / max(1e-9, fin_busy_ms),
        "fin_fp_frac": fin_fp_ms / max(1e-9, fin_busy_ms),
        "plan_tail_idle_ms": t - sum(p_worker_busy_ms) / p_n,
        "fin_tail_idle_ms": (t - sum(f_worker_busy_ms) / f_n) if f_n else 0.0,
        "total_phys_util": total_eff_core_ms / max(1e-9, phys_core_slots_ms),
        "effective_throughput_cores": base_core_ms / max(1e-9, t),
        "co_located_pf_core_ms": co_located_pf_time,
        "co_located_pp_core_ms": co_located_pp_time,
        "same_core_finishes": same_core_finishes,
        "cross_core_finishes": cross_core_finishes,
        "inline_tiny_finishes": inline_tiny_finishes,
        "inline_elastic_finishes": inline_elastic_finishes,
        "open_cross_core_pct": 100.0 * open_cross_core / max(1, open_handovers),
        "total_xfer_ms": total_xfer_ms,
        "total_l2_spill_ms": total_l2_spill_ms,
        "total_sync_ms": total_sync_ms,
        "peak_pending_blocks": peak_pending_blocks,
        "peak_pending_mib": peak_pending_bytes / (1024 * 1024),
        "peak_pre_cap_mib": peak_pre_cap_bytes / (1024 * 1024),
        "e_pair_model": e_pair,
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="")
    ap.add_argument("--csv", default="", help="Optional path to wd-x4-blocks.csv; defaults to git show 0d055ac5")
    args = ap.parse_args()

    if args.csv:
        csv_text = open(args.csv, "r", encoding="utf-8").read()
    else:
        csv_text = subprocess.check_output(
            ["git", "show", f"{BASE_REF_COMMIT}:{BASE_CSV_PATH}"], text=True
        )
    raw_blocks = load_clean_blocks(csv_text)

    # Fresh v0.5.38 i9-10900K regimes (base_core_ms = 1216.8 ms minus ~24 ms magic_scan => ~1193 ms worker work)
    # Fixed residual: ~2.40 ms magic_scan wall + ~2.45 ms teardown/spawn residual = ~4.85 ms
    fixed_ms = I9_V0538_MAGIC_SCAN_WALL_MS + I9_V0538_TEARDOWN_WALL_MS
    regimes = {
        "x4_A_700P_493F": (700.0, 493.0, fixed_ms),   # 58.7:41.3 (Finish ~v0.5.33)
        "x4_B_740P_453F": (740.0, 453.0, fixed_ms),   # 62.0:38.0 (central v0.5.38)
        "x4_C_800P_393F": (800.0, 393.0, fixed_ms),   # 67.1:32.9 (Plan-heavy v0.5.38)
        "distinct_80_20": (5000.0, 1214.0, 10.0),     # fresh v0.5.38 distinct (631 ms)
        "runs_40_60": (70.0, 105.0, 2.0),             # kernel-fault heavy guard
    }

    results: Dict[str, object] = {
        "meta": {
            "base_csv": f"{BASE_REF_COMMIT}:{BASE_CSV_PATH}",
            "i9_v0538_call_ms": I9_V0538_CALL_MS,
            "i9_v0538_user_ms": I9_V0538_USER_MS,
            "i9_v0538_sys_ms": I9_V0538_SYS_MS,
            "fixed_wall_ms": fixed_ms,
            "l2_bytes": L2_BYTES,
        },
        "baseline_check": [],
        "topology_sweep": [],
        "smt_contention_sweep": [],
        "xfer_sweep": [],
        "window_sweep": [],
        "regime_sweep": [],
        "falsification_frontier": [],
        "unpinned_mc": [],
    }

    # 1. Baseline calibration check (base_homo, 10W)
    print("=== 1. Baseline Calibration (base_homo 10W vs i9 v0.5.38 127.09 ms) ===")
    base_by_regime = {}
    for rname, (pm, fm, fx) in regimes.items():
        blks = scale_blocks(raw_blocks, pm, fm)
        res = simulate(blks, SimParams(topology="base_homo", p_workers=10, f_workers=0, window=40, fixed_wall_ms=fx))
        res["regime"] = rname
        results["baseline_check"].append(res)
        base_by_regime[rname] = res["wall_ms"]
        print(f"  {rname:16s}: wall={res['wall_ms']:6.2f} ms (base_core={res['base_core_ms']:6.1f}, xfer={res['total_xfer_ms']:4.1f}, open_cross={res['open_cross_core_pct']:5.1f}%, peak_blk={res['peak_pending_blocks']:2d}, peak_live={res['peak_pending_mib']:5.2f} MiB, peak_precap={res['peak_pre_cap_mib']:5.2f} MiB)")

    # 2. Topology & F sweep on central regime x4_B_740P_453F at neutral SMT (alpha_pf=1.25, beta_fp=1.25, c_xfer=45us, c_l2=12us, c_sync=4us)
    blks_b = scale_blocks(raw_blocks, *regimes["x4_B_740P_453F"][:2])
    fx_b = regimes["x4_B_740P_453F"][2]
    print("\n=== 2. Topology x F Sweep (x4_B 740P/453F, alpha_pf=1.25, beta_fp=1.25, c_xfer=45us, c_l2=12us, c_sync=4us) ===")
    for topo in ["T1_role_pinned", "T2_sibling_paired", "T3_sibling_inline_tiny", "T4_role_inline_tiny"]:
        for f_n in [2, 4, 6, 8, 10]:
            res = simulate(blks_b, SimParams(topology=topo, p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx_b))
            res["regime"] = "x4_B_740P_453F"
            res["speedup_vs_base"] = base_by_regime["x4_B_740P_453F"] / res["wall_ms"]
            res["delta_ms_vs_base"] = res["wall_ms"] - base_by_regime["x4_B_740P_453F"]
            results["topology_sweep"].append(res)
            print(f"  {topo:23s} F={f_n:2d}: wall={res['wall_ms']:6.2f} ms ({res['delta_ms_vs_base']:+6.2f} ms, {res['speedup_vs_base']:.3f}x) | extra={res['extra_compute_ms']:+6.1f}ms ({res['extra_compute_pct']:+4.1f}%) | P_solo={res['plan_solo_frac']*100:4.1f}% P_pf={res['plan_pf_frac']*100:4.1f}% | cross={res['open_cross_core_pct']:5.1f}% xfer={res['total_xfer_ms']:4.1f} l2sp={res['total_l2_spill_ms']:4.1f} sync={res['total_sync_ms']:4.1f} | tailP={res['plan_tail_idle_ms']:4.2f} tailF={res['fin_tail_idle_ms']:4.2f}")

    # 3. Unpinned T0 Monte Carlo (20 random CFS placements per F)
    print("\n=== 3. T0_unpinned Monte Carlo (20 seeds, alpha_pp=1.65, alpha_pf=1.25, beta_fp=1.25) ===")
    for f_n in [4, 6, 8, 10]:
        walls = []
        pps = []
        crosses = []
        for s in range(20):
            res = simulate(blks_b, SimParams(topology="T0_unpinned", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx_b, seed=100 + s))
            walls.append(res["wall_ms"])
            pps.append(res["plan_pp_frac"] * 100.0)
            crosses.append(res["open_cross_core_pct"])
        rec = {
            "F": f_n,
            "n_seeds": 20,
            "wall_min": min(walls),
            "wall_med": statistics.median(walls),
            "wall_mean": statistics.mean(walls),
            "wall_max": max(walls),
            "plan_pp_pct_med": statistics.median(pps),
            "open_cross_pct_med": statistics.median(crosses),
            "delta_med_vs_base": statistics.median(walls) - base_by_regime["x4_B_740P_453F"],
        }
        results["unpinned_mc"].append(rec)
        print(f"  T0_unpinned F={f_n:2d}: min={rec['wall_min']:6.2f} med={rec['wall_med']:6.2f} max={rec['wall_max']:6.2f} ms ({rec['delta_med_vs_base']:+6.2f} ms) | P_pp_med={rec['plan_pp_pct_med']:4.1f}% cross_med={rec['open_cross_pct_med']:5.1f}%")

    # 4. SMT contention sweep (alpha_pf, beta_fp) for F=6 and F=10 across T1 vs T3
    print("\n=== 4. SMT Contention Sweep (x4_B, T1_role_pinned vs T3_sibling_inline_tiny, c_xfer=45us) ===")
    pairs = [
        (1.05, 1.10), (1.15, 1.15), (1.20, 1.25), (1.25, 1.25),
        (1.30, 1.35), (1.35, 1.40), (1.45, 1.45), (1.55, 1.55),
        (1.65, 1.65), (1.80, 1.80), (1.35, 1.15), (1.15, 1.40),
    ]
    for f_n in [4, 6, 10]:
        for apf, bfp in pairs:
            r1 = simulate(blks_b, SimParams(topology="T1_role_pinned", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx_b, alpha_pf=apf, beta_fp=bfp))
            r3 = simulate(blks_b, SimParams(topology="T3_sibling_inline_tiny", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx_b, alpha_pf=apf, beta_fp=bfp))
            rec = {
                "F": f_n, "alpha_pf": apf, "beta_fp": bfp,
                "E_pair": (1.0/apf + 1.0/bfp),
                "T1_wall": r1["wall_ms"], "T3_wall": r3["wall_ms"],
                "T3_minus_T1_ms": r3["wall_ms"] - r1["wall_ms"],
                "T3_vs_base_ms": r3["wall_ms"] - base_by_regime["x4_B_740P_453F"],
                "T3_extra_core_ms": r3["extra_compute_ms"],
            }
            results["smt_contention_sweep"].append(rec)
            if f_n in (6, 10):
                print(f"  F={f_n:2d} (a={apf:.2f}, b={bfp:.2f}, E={rec['E_pair']:.3f}): T1={r1['wall_ms']:6.2f}  T3={r3['wall_ms']:6.2f}  T3-T1={rec['T3_minus_T1_ms']:+5.2f}  vs_base={rec['T3_vs_base_ms']:+6.2f}  extra={r3['extra_compute_ms']:+6.1f}ms")

    # 5. Cross-core transfer sensitivity (T1 vs T3 at F=6, F=10, alpha_pf=beta_fp=1.25)
    print("\n=== 5. Cross-core Transfer Cost Sweep (x4_B, alpha_pf=beta_fp=1.25, F=6,10) ===")
    for f_n in [4, 6, 10]:
        for cx in [0.0, 20.0, 45.0, 90.0, 150.0]:
            r1 = simulate(blks_b, SimParams(topology="T1_role_pinned", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx_b, c_xfer_us_per_343k=cx))
            r3 = simulate(blks_b, SimParams(topology="T3_sibling_inline_tiny", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx_b, c_xfer_us_per_343k=cx))
            rec = {
                "F": f_n, "c_xfer_us": cx,
                "T1_wall": r1["wall_ms"], "T1_cross_pct": r1["open_cross_core_pct"],
                "T3_wall": r3["wall_ms"], "T3_cross_pct": r3["open_cross_core_pct"],
                "T3_minus_T1_ms": r3["wall_ms"] - r1["wall_ms"],
            }
            results["xfer_sweep"].append(rec)
            print(f"  F={f_n:2d} c_xfer={cx:5.1f}us: T1={r1['wall_ms']:6.2f} ({r1['open_cross_core_pct']:4.1f}% cross) | T3={r3['wall_ms']:6.2f} ({r3['open_cross_core_pct']:4.1f}% cross) | T3-T1={rec['T3_minus_T1_ms']:+6.2f} ms")

    # 6. Window size sweep (residency vs wall for T3 F=6,10 and base_homo)
    print("\n=== 6. Window Size Sweep (x4_B, T3_sibling_inline_tiny, alpha_pf=beta_fp=1.25) ===")
    for f_n in [6, 10]:
        for w in [12, 16, 20, 24, 32, 40, 64]:
            r = simulate(blks_b, SimParams(topology="T3_sibling_inline_tiny", p_workers=10, f_workers=f_n, window=w, fixed_wall_ms=fx_b))
            results["window_sweep"].append(r)
            print(f"  F={f_n:2d} W={w:2d}: wall={r['wall_ms']:6.2f} ms | peak_blk={r['peak_pending_blocks']:2d} live={r['peak_pending_mib']:5.2f} MiB precap={r['peak_pre_cap_mib']:5.2f} MiB | cross={r['open_cross_core_pct']:4.1f}% | tailP={r['plan_tail_idle_ms']:4.2f} tailF={r['fin_tail_idle_ms']:4.2f}")

    # 7. Regime sweep (guard corpora: x4_A/B/C, distinct, runs) at F=6 & F=10, alpha_pf=1.25, beta_fp=1.25
    print("\n=== 7. Regime / Guard Corpus Sweep (alpha_pf=1.25, beta_fp=1.25, T3 vs base_homo) ===")
    for rname, (pm, fm, fx) in regimes.items():
        blks = scale_blocks(raw_blocks, pm, fm)
        base_w = base_by_regime[rname]
        for f_n in [4, 6, 10]:
            r1 = simulate(blks, SimParams(topology="T1_role_pinned", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx))
            r3 = simulate(blks, SimParams(topology="T3_sibling_inline_tiny", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx))
            rec = {
                "regime": rname, "F": f_n, "base_wall": base_w,
                "T1_wall": r1["wall_ms"], "T1_ratio": r1["wall_ms"] / base_w,
                "T3_wall": r3["wall_ms"], "T3_ratio": r3["wall_ms"] / base_w,
                "T3_cross_pct": r3["open_cross_core_pct"],
                "T3_extra_pct": r3["extra_compute_pct"],
            }
            results["regime_sweep"].append(rec)
            print(f"  {rname:16s} F={f_n:2d}: base={base_w:6.2f} | T1={r1['wall_ms']:6.2f} ({rec['T1_ratio']:.3f}x) | T3={r3['wall_ms']:6.2f} ({rec['T3_ratio']:.3f}x, cross={rec['T3_cross_pct']:4.1f}%, extra={rec['T3_extra_pct']:+4.1f}%)")

    # 8. Exact falsification frontier: binary-search critical symmetric alpha* (= beta*) where wall == base (and == 0.95*base)
    print("\n=== 8. Exact Falsification Frontier (symmetric alpha_pf = beta_fp = a*) ===")
    for rname in ["x4_A_700P_493F", "x4_B_740P_453F", "x4_C_800P_393F", "distinct_80_20"]:
        blks = scale_blocks(raw_blocks, *regimes[rname][:2])
        fx = regimes[rname][2]
        base_w = base_by_regime[rname]
        for topo in ["T1_role_pinned", "T3_sibling_inline_tiny"]:
            for f_n in [4, 6, 10]:
                def solve(target_wall: float) -> float:
                    lo, hi = 1.00, 3.00
                    for _ in range(28):
                        mid = 0.5 * (lo + hi)
                        w = simulate(blks, SimParams(topology=topo, p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx, alpha_pf=mid, beta_fp=mid))["wall_ms"]
                        if w < target_wall:
                            lo = mid
                        else:
                            hi = mid
                    return 0.5 * (lo + hi)
                a_be = solve(base_w)
                a_5p = solve(0.95 * base_w)
                rec = {
                    "regime": rname, "topology": topo, "F": f_n,
                    "base_wall_ms": base_w,
                    "alpha_breakeven": a_be, "E_pair_breakeven": 2.0 / a_be,
                    "alpha_5pct_gain": a_5p, "E_pair_5pct_gain": 2.0 / a_5p,
                }
                results["falsification_frontier"].append(rec)
                print(f"  {rname:16s} {topo:22s} F={f_n:2d}: break-even a*={a_be:.3f} (E_pair>={2.0/a_be:.3f}) | -5% gain a*={a_5p:.3f} (E_pair>={2.0/a_5p:.3f})")

    if args.out:
        with open(args.out, "w", encoding="utf-8") as fh:
            json.dump(results, fh, indent=2)
        print(f"\nWrote {args.out}")


if __name__ == "__main__":
    main()
