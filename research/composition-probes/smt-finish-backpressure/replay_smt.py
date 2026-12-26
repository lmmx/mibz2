#!/usr/bin/env python3
"""Deterministic event-driven per-core-pair SMT-contention replay & priced cost model.

Reads real block telemetry from research/direct-plan-finish-split @ 0d055ac5
(wd-x4-blocks.csv, 1,724 blocks; 932 Open = 99.996% of 838,800,784 B).

Explicitly distinguishes:
  - hypothetical additional compute offloaded onto SMT siblings,
  - dynamic per-core-pair SMT co-run slowdown (NOT a flat whole-call multiplier),
  - cross-core Program+tape read transfer & recycled-Buffer dirty-line RFOs,
  - global Mutex lock/unlock & futex_wake overhead (unguarded vs waiter-guarded,
    un-piggybacked vs piggybacked buffer return),
  - cold Buffer allocations (878.9 KiB pre_cap each on Wikidata),
  - excess L3 residency tax (>10 MiB live in-flight bytes),
  - tail drain & solo-core tail speedup,
  - unpinned CFS Plan+Plan mis-pairing penalty,
  - exact falsification threshold E_smt* (and symmetric alpha* = 2/E_smt*).
"""

from __future__ import annotations

import argparse
import csv
import io
import json
import math
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Optional, Tuple

REF_COMMIT = "0d055ac5798d815749a3bc34a2e9dde37f2a84e8"
REF_CSV = "research/composition-probes/direct-plan-finish-split/results/wd-x4-blocks.csv"

BASE_I9_WALL_MS = 125.77
BASE_I9_CORE_MS = 1209.2
TARGET_FOLLOWUP_MS = BASE_I9_WALL_MS * 0.98  # 123.25 ms
TARGET_PROMOTE_MS = BASE_I9_WALL_MS * 0.95   # 119.48 ms

SCENARIOS = {
    "A_58_42": (700.0, 509.2),
    "V0533_64_36": (770.0, 439.2),  # stage-counters-i9 v0.5.33 ratio 888:505 scaled to 1209.2
    "B_66_34": (800.0, 409.2),
    "C_81_19": (980.0, 229.2),
}

# Cost bands: (c_xfer ns/64B, c_rfo ns/64B, c_lock us, c_wake us, c_alloc us, c_l3 pct/MiB>10, t_fixed ms)
COST_BANDS = {
    "low":  dict(c_xfer_ns=0.25, c_rfo_ns=0.15, c_lock_us=0.15, c_wake_us=0.80, c_alloc_us=15.0, c_l3_pct_per_mib=0.000, t_fixed_ms=2.40),
    "mid":  dict(c_xfer_ns=0.55, c_rfo_ns=0.40, c_lock_us=0.40, c_wake_us=2.00, c_alloc_us=40.0, c_l3_pct_per_mib=0.004, t_fixed_ms=4.85),
    "high": dict(c_xfer_ns=1.00, c_rfo_ns=0.80, c_lock_us=1.00, c_wake_us=4.50, c_alloc_us=80.0, c_l3_pct_per_mib=0.010, t_fixed_ms=6.50),
}


@dataclass(frozen=True)
class Block:
    idx: int
    is_prog: bool
    out_bytes: int
    plan_ns: float       # clean min-of-4-copies scaled to scenario
    finish_ns: float     # clean min-of-4-copies fresh scaled to scenario
    pending_bytes: int   # prog_heap + tape
    pre_cap: int         # allocated Buffer.pre capacity


@dataclass(frozen=True)
class SimConfig:
    p_workers: int = 10
    f_workers: int = 6
    policy: str = "elastic"          # strict | elastic | tail_stop
    bp_mode: str = "byte_cap"        # block_window | byte_cap
    w_blk: int = 40                  # hard block-window cap (or slot cap in byte_cap)
    w_bytes: int = 6 * 1024 * 1024   # byte budget for byte_cap
    topology: str = "sibling_local"  # global_fifo | global_lifo | sibling_local
    piggyback: bool = True           # return Buffer inside take_finish (1 lock vs 2)
    waiter_guard: bool = True        # skip futex_wake when waiters == 0
    inline_tiny_bytes: int = 0       # 0 = disabled, else inline finish when i==front and out<=threshold
    detach_tiny_bytes: int = 0       # 0 = disabled, else copy tiny block (<=N B) out so 879KiB Buffer stays on Plan core
    batch_peel: bool = False         # peel contiguous ready prefix to each block's orig_core sibling mailbox
    beta_p: float = 1.25             # Plan slowdown while co-running with Finish
    beta_f: float = 1.25             # Finish slowdown while co-running with Plan
    p_mis: float = 0.0               # probability a Plan worker is CFS-mispaired with another Plan
    beta_pp: float = 1.80            # slowdown of each Plan when two Plans share one physical core
    est_bytes_per_inflight: int = 350_000  # conservative reservation for in-flight Open block


def load_blocks(repo: Optional[Path] = None, csv_path: Optional[Path] = None) -> List[Block]:
    if csv_path is not None:
        raw = csv_path.read_text()
    else:
        cmd = ["git"]
        if repo is not None:
            cmd += ["-C", str(repo)]
        cmd += ["show", f"{REF_COMMIT}:{REF_CSV}"]
        raw = subprocess.check_output(cmd, text=True)
    rows = list(csv.DictReader(io.StringIO(raw)))
    n_x1 = 431
    assert len(rows) == 4 * n_x1, f"expected 1724 rows, got {len(rows)}"
    # Strip CFS preemption spikes via min-of-4-copies (same method as RECONCILIATION.md).
    clean_p = [min(float(rows[c * n_x1 + i]["plan_ns"]) for c in range(4)) for i in range(n_x1)]
    clean_f = [min(float(rows[c * n_x1 + i]["finish_fresh_ns"]) for c in range(4)) for i in range(n_x1)]
    blocks: List[Block] = []
    for i, r in enumerate(rows):
        b_idx = i % n_x1
        blocks.append(Block(
            idx=i,
            is_prog=(r["is_program"] == "1"),
            out_bytes=int(r["out_bytes"]),
            plan_ns=clean_p[b_idx],
            finish_ns=clean_f[b_idx],
            pending_bytes=int(r["prog_heap_bytes"]) + int(r["tape_bytes"]),
            pre_cap=int(r["pre_cap"]),
        ))
    return blocks


def scale_blocks(blocks: List[Block], plan_core_ms: float, fin_core_ms: float) -> List[Block]:
    sum_p = sum(b.plan_ns for b in blocks)
    sum_f = sum(b.finish_ns for b in blocks)
    sp = (plan_core_ms * 1e6) / sum_p
    sf = (fin_core_ms * 1e6) / sum_f
    return [
        Block(
            idx=b.idx,
            is_prog=b.is_prog,
            out_bytes=b.out_bytes,
            plan_ns=b.plan_ns * sp,
            finish_ns=b.finish_ns * sf,
            pending_bytes=b.pending_bytes,
            pre_cap=b.pre_cap,
        )
        for b in blocks
    ]


def simulate(blocks: List[Block], cfg: SimConfig) -> Dict[str, float]:
    n = len(blocks)
    p_n = cfg.p_workers
    f_n = cfg.f_workers

    # Helper slots sit on SMT siblings of physical cores 0..f_n.
    # For Plan workers, core indices are 0..p_n.
    plan_job: List[Optional[Tuple[int, float, int, int, int]]] = [None] * p_n
    # tuple: (block_idx, rem_ns, buf_id, is_steal_finish, orig_core)
    fin_job: List[Optional[Tuple[int, float, int, int]]] = [None] * f_n
    # tuple: (block_idx, rem_ns, buf_id, orig_core)

    plan_done = [False] * p_n
    pending: List[Optional[Tuple[int, int, int]]] = [None] * n  # (buf_id, orig_core, bytes); bid=-1 for detached tiny
    fin_mailboxes: List[List[Tuple[int, int, int, int]]] = [[] for _ in range(f_n)]  # (idx, bid, orig_core, pbytes)
    detached_tiny_count = 0

    next_i = 0
    front_i = 0
    pending_bytes = 0
    inflight_plan_bytes = 0
    inflight_fin_bytes = 0

    # Buffer pool accounting: each buffer tracks (last_core, max_cap_seen)
    buf_last_core: List[int] = []
    buf_cap: List[int] = []
    free_global: List[int] = []
    free_per_core: List[List[int]] = [[] for _ in range(p_n)]
    alloc_count = 0
    live_buffers = 0
    peak_live_buffers = 0
    peak_pending_bytes = 0
    peak_live_bytes = 0

    def get_buf(core: int, cap_need: int) -> Tuple[int, bool]:
        nonlocal alloc_count, live_buffers, peak_live_buffers
        bid: Optional[int] = None
        if cfg.topology == "sibling_local":
            if free_per_core[core]:
                bid = free_per_core[core].pop()
            elif free_global:
                bid = free_global.pop()
            else:
                for k in range(p_n):
                    if free_per_core[k]:
                        bid = free_per_core[k].pop()
                        break
        elif cfg.topology == "global_lifo":
            if free_global:
                bid = free_global.pop()
        elif cfg.topology == "global_fifo":
            if free_global:
                bid = free_global.pop(0)
        else:
            raise ValueError(cfg.topology)

        if bid is None:
            bid = len(buf_last_core)
            buf_last_core.append(core)
            buf_cap.append(max(cap_need, 13))
            alloc_count += 1
        else:
            if cap_need > buf_cap[bid]:
                buf_cap[bid] = cap_need
        live_buffers += 1
        if live_buffers > peak_live_buffers:
            peak_live_buffers = live_buffers
        return bid, (buf_last_core[bid] != core)

    def ret_buf(bid: int, core: int) -> None:
        nonlocal live_buffers
        if bid < 0:
            return
        live_buffers -= 1
        buf_last_core[bid] = core
        if cfg.topology == "sibling_local":
            free_per_core[core].append(bid)
        else:
            free_global.append(bid)

    # Metrics
    t_ns = 0.0
    plan_solo_ns = 0.0
    plan_corun_ns = 0.0
    fin_solo_ns = 0.0
    fin_corun_ns = 0.0
    last_plan_end_ns = 0.0
    xfer_bytes = 0
    rfo_bytes = 0
    xfer_blocks = 0
    inline_tiny_count = 0
    lock_ops = 0
    wake_ops = 0
    skipped_wakes = 0
    plan_steal_count = 0
    plan_waiting_ns = 0.0
    fin_waiting_ns = 0.0
    eff_mis_factor = 1.0 + cfg.p_mis * (cfg.beta_pp - 1.0)

    def can_plan_take() -> bool:
        if next_i >= n:
            return False
        if cfg.bp_mode == "block_window":
            return (next_i - front_i) < cfg.w_blk
        # byte_cap: always allow head block so arbitrarily large blocks never deadlock.
        if next_i == front_i:
            return True
        if (next_i - front_i) >= cfg.w_blk:
            return False
        return (pending_bytes + inflight_plan_bytes) < cfg.w_bytes

    def take_finish_for(core: int, is_plan_worker: bool) -> Optional[Tuple[int, int, int, int]]:
        nonlocal front_i, pending_bytes, inflight_fin_bytes, xfer_bytes, xfer_blocks, lock_ops
        if front_i >= n or pending[front_i] is None:
            return None
        bid, orig_core, pbytes = pending[front_i]
        pending[front_i] = None
        pending_bytes -= pbytes
        inflight_fin_bytes += pbytes
        idx = front_i
        front_i += 1
        lock_ops += 1
        if orig_core != core:
            xfer_bytes += pbytes
            xfer_blocks += 1
        if is_plan_worker:
            return (idx, bid, orig_core, 1)
        return (idx, bid, orig_core, 0)

    def batch_peel_ready() -> None:
        nonlocal front_i, pending_bytes, inflight_fin_bytes, lock_ops
        while front_i < n and pending[front_i] is not None:
            bid, orig_core, pbytes = pending[front_i]
            pending[front_i] = None
            pending_bytes -= pbytes
            inflight_fin_bytes += pbytes
            # Route directly to orig_core's helper mailbox if present; else least-loaded helper mailbox.
            if orig_core < f_n:
                dst_h = orig_core
            else:
                dst_h = min(range(f_n), key=lambda h: len(fin_mailboxes[h]) + (1 if fin_job[h] is not None else 0))
            fin_mailboxes[dst_h].append((front_i, bid, orig_core, pbytes))
            front_i += 1
            lock_ops += 1

    def assign_all() -> None:
        nonlocal next_i, inflight_plan_bytes, rfo_bytes, lock_ops, wake_ops, skipped_wakes
        nonlocal plan_steal_count, peak_pending_bytes, peak_live_bytes, xfer_bytes, xfer_blocks

        if cfg.batch_peel and f_n > 0:
            was_idle = [fin_job[fc] is None for fc in range(f_n)]
            batch_peel_ready()
            # 1a. Helpers pop their own sibling mailbox first.
            for fc in range(f_n):
                if fin_job[fc] is None and fin_mailboxes[fc]:
                    idx, bid, oc, _ = fin_mailboxes[fc].pop(0)
                    if oc != fc:
                        xfer_bytes += blocks[idx].pending_bytes
                        xfer_blocks += 1
                    fin_job[fc] = (idx, blocks[idx].finish_ns, bid, oc)
                    if not cfg.waiter_guard or was_idle[fc]:
                        wake_ops += 1
                    else:
                        skipped_wakes += 1
            # 1b. Idle helpers steal if another mailbox has queued depth >= 1 (own sibling preferred).
            for fc in range(f_n):
                if fin_job[fc] is None:
                    donor = max(range(f_n), key=lambda h: len(fin_mailboxes[h]))
                    if fin_mailboxes[donor]:
                        idx, bid, oc, _ = fin_mailboxes[donor].pop(0)
                        if oc != fc:
                            xfer_bytes += blocks[idx].pending_bytes
                            xfer_blocks += 1
                        fin_job[fc] = (idx, blocks[idx].finish_ns, bid, oc)
        else:
            # Original strictly-front Finish dispatch.
            while front_i < n and pending[front_i] is not None:
                _, orig_core, _ = pending[front_i]
                target_fc: Optional[int] = None
                if cfg.topology == "sibling_local" and orig_core < f_n and fin_job[orig_core] is None:
                    target_fc = orig_core
                else:
                    for fc in range(f_n):
                        if fin_job[fc] is None:
                            target_fc = fc
                            break
                if target_fc is None:
                    break
                got = take_finish_for(target_fc, False)
                if got is None:
                    break
                idx, bid, oc, _ = got
                fin_job[target_fc] = (idx, blocks[idx].finish_ns, bid, oc)

        # 2. Assign Plan workers.
        for pc in range(p_n):
            if plan_job[pc] is not None or plan_done[pc]:
                continue
            if can_plan_take():
                idx = next_i
                next_i += 1
                lock_ops += 1
                bid, cross_core = get_buf(pc, blocks[idx].pre_cap if blocks[idx].is_prog else blocks[idx].out_bytes)
                if cross_core:
                    rfo_bytes += blocks[idx].pending_bytes
                inflight_plan_bytes += cfg.est_bytes_per_inflight if blocks[idx].is_prog else blocks[idx].out_bytes
                plan_job[pc] = (idx, blocks[idx].plan_ns, bid, 0, pc)
            elif cfg.policy == "elastic" and cfg.batch_peel and any(fin_mailboxes):
                # Elastic Plan worker steals from its own mailbox first, else deepest mailbox.
                donor = pc if (pc < f_n and fin_mailboxes[pc]) else max(range(f_n), key=lambda h: len(fin_mailboxes[h]))
                if fin_mailboxes[donor]:
                    idx, bid, oc, _ = fin_mailboxes[donor].pop(0)
                    if oc != pc:
                        xfer_bytes += blocks[idx].pending_bytes
                        xfer_blocks += 1
                    plan_steal_count += 1
                    lock_ops += 1
                    plan_job[pc] = (idx, blocks[idx].finish_ns, bid, 1, oc)
            elif cfg.policy == "elastic" and front_i < n and pending[front_i] is not None:
                got = take_finish_for(pc, True)
                if got is not None:
                    idx, bid, oc, _ = got
                    plan_steal_count += 1
                    plan_job[pc] = (idx, blocks[idx].finish_ns, bid, 1, oc)
            elif next_i >= n and cfg.policy in ("strict", "tail_stop", "elastic"):
                has_mail = cfg.batch_peel and any(fin_mailboxes)
                if cfg.policy != "elastic" or (not has_mail and (front_i >= n or pending[front_i] is None)):
                    plan_done[pc] = True

        if pending_bytes > peak_pending_bytes:
            peak_pending_bytes = pending_bytes
        live_b = pending_bytes + inflight_fin_bytes + inflight_plan_bytes
        if live_b > peak_live_bytes:
            peak_live_bytes = live_b

    # Main event loop
    assign_all()
    while front_i < n or any(j is not None for j in plan_job) or any(j is not None for j in fin_job):
        # Compute instantaneous rate for each core
        plan_rates = [0.0] * p_n
        fin_rates = [0.0] * f_n
        min_dt = math.inf
        any_running = False

        for pc in range(p_n):
            pj = plan_job[pc]
            has_f = (pc < f_n and fin_job[pc] is not None)
            if pj is not None:
                any_running = True
                is_steal = (pj[3] == 1)
                if has_f:
                    r = (1.0 / cfg.beta_f) if is_steal else (1.0 / (cfg.beta_p * eff_mis_factor))
                else:
                    r = 1.0 if is_steal else (1.0 / eff_mis_factor)
                plan_rates[pc] = r
                dt = pj[1] / r
                if dt < min_dt:
                    min_dt = dt
        for fc in range(f_n):
            fj = fin_job[fc]
            has_p = (plan_job[fc] is not None)
            if fj is not None:
                any_running = True
                r = (1.0 / cfg.beta_f) if has_p else 1.0
                fin_rates[fc] = r
                dt = fj[1] / r
                if dt < min_dt:
                    min_dt = dt

        if not any_running:
            raise RuntimeError(f"DEADLOCK in replay at t={t_ns} front={front_i} next={next_i} n={n}")

        t_ns += min_dt
        for pc in range(p_n):
            pj = plan_job[pc]
            if pj is not None:
                has_f = (pc < f_n and fin_job[pc] is not None)
                if pj[3] == 0:
                    if has_f:
                        plan_corun_ns += min_dt
                    else:
                        plan_solo_ns += min_dt
                else:
                    if has_f:
                        fin_corun_ns += min_dt
                    else:
                        fin_solo_ns += min_dt
            elif not plan_done[pc]:
                plan_waiting_ns += min_dt

        for fc in range(f_n):
            fj = fin_job[fc]
            if fj is not None:
                if plan_job[fc] is not None:
                    fin_corun_ns += min_dt
                else:
                    fin_solo_ns += min_dt
            elif front_i < n:
                fin_waiting_ns += min_dt

        # Advance jobs and collect completions
        eps = 1e-6
        completed_plan: List[int] = []
        completed_fin: List[int] = []
        for pc in range(p_n):
            pj = plan_job[pc]
            if pj is not None:
                rem = pj[1] - plan_rates[pc] * min_dt
                if rem <= eps:
                    completed_plan.append(pc)
                else:
                    plan_job[pc] = (pj[0], rem, pj[2], pj[3], pj[4])
        for fc in range(f_n):
            fj = fin_job[fc]
            if fj is not None:
                rem = fj[1] - fin_rates[fc] * min_dt
                if rem <= eps:
                    completed_fin.append(fc)
                else:
                    fin_job[fc] = (fj[0], rem, fj[2], fj[3])

        for pc in completed_plan:
            idx, _, bid, is_steal, orig_core = plan_job[pc]
            plan_job[pc] = None
            b = blocks[idx]
            if is_steal == 0:
                inflight_plan_bytes -= cfg.est_bytes_per_inflight if b.is_prog else b.out_bytes
                last_plan_end_ns = t_ns
                # Check inline_tiny fast path (exact ordered offset: only when idx == front_i!)
                if cfg.inline_tiny_bytes > 0 and idx == front_i and b.out_bytes <= cfg.inline_tiny_bytes:
                    front_i += 1
                    inline_tiny_count += 1
                    ret_buf(bid, pc)
                    lock_ops += 1
                    if not cfg.waiter_guard:
                        wake_ops += 1
                    else:
                        skipped_wakes += 1
                    # Charge inline finish time on this Plan core via immediate next step?
                    # Tiny blocks take ~0.4us; negligible vs 100ms, still add directly to t_ns share.
                    plan_solo_ns += b.finish_ns
                # Check detach_tiny fast path: copy tiny literal out so 879 KiB Buffer stays hot on Plan core!
                elif cfg.detach_tiny_bytes > 0 and b.out_bytes <= cfg.detach_tiny_bytes:
                    ret_buf(bid, pc)
                    detached_tiny_count += 1
                    pending[idx] = (-1, pc, b.out_bytes)
                    pending_bytes += b.out_bytes
                    lock_ops += 1
                    if idx == front_i:
                        any_fin_idle = any(fin_job[fc] is None for fc in range(f_n))
                        if any_fin_idle:
                            wake_ops += 1
                        else:
                            skipped_wakes += 1
                    elif not cfg.waiter_guard:
                        wake_ops += 1
                    else:
                        skipped_wakes += 1
                else:
                    pending[idx] = (bid, pc, b.pending_bytes)
                    pending_bytes += b.pending_bytes
                    lock_ops += 1
                    if idx == front_i:
                        any_fin_idle = any(fin_job[fc] is None for fc in range(f_n))
                        if any_fin_idle:
                            wake_ops += 1
                        else:
                            skipped_wakes += 1
                    elif not cfg.waiter_guard:
                        wake_ops += 1
                    else:
                        skipped_wakes += 1
            else:
                inflight_fin_bytes -= b.pending_bytes
                ret_buf(bid, pc)
                lock_ops += 1  # elastic finish returns buffer on same core
                if not cfg.waiter_guard:
                    wake_ops += 1
                else:
                    skipped_wakes += 1

        for fc in completed_fin:
            idx, _, bid, orig_core = fin_job[fc]
            fin_job[fc] = None
            b = blocks[idx]
            inflight_fin_bytes -= b.pending_bytes
            ret_buf(bid, fc)
            if not cfg.piggyback:
                lock_ops += 1  # separate lock for free.push(buf)
                if not cfg.waiter_guard:
                    wake_ops += 1
                else:
                    # Waiter-guarded skips wake when no Plan is waiting
                    if any(plan_job[pc] is None and not plan_done[pc] for pc in range(p_n)):
                        wake_ops += 1
                    else:
                        skipped_wakes += 1

        assign_all()

    raw_ms = t_ns / 1e6
    tail_drain_ms = max(0.0, (t_ns - last_plan_end_ns) / 1e6)
    plan_work_ms = (plan_solo_ns + plan_corun_ns) / 1e6
    fin_work_ms = (fin_solo_ns + fin_corun_ns) / 1e6
    # SMT co-run tax = actual wall-ms lost due to Plan/Finish sharing a core vs rate 1.0
    plan_ideal_ms = sum(b.plan_ns for b in blocks) / 1e6
    fin_ideal_ms = sum(b.finish_ns for b in blocks) / 1e6
    plan_tax_ms = max(0.0, plan_work_ms - plan_ideal_ms)
    fin_tax_ms = max(0.0, fin_work_ms - fin_ideal_ms)
    total_pre_cap_mib = sum(buf_cap) / (1024 * 1024)

    return dict(
        raw_decode_ms=raw_ms,
        tail_drain_ms=tail_drain_ms,
        plan_solo_ms=plan_solo_ns / 1e6,
        plan_corun_ms=plan_corun_ns / 1e6,
        fin_solo_ms=fin_solo_ns / 1e6,
        fin_corun_ms=fin_corun_ns / 1e6,
        plan_tax_core_ms=plan_tax_ms,
        fin_tax_core_ms=fin_tax_ms,
        plan_wait_core_ms=plan_waiting_ns / 1e6,
        fin_wait_core_ms=fin_waiting_ns / 1e6,
        xfer_mib=xfer_bytes / (1024 * 1024),
        rfo_mib=rfo_bytes / (1024 * 1024),
        xfer_blocks=float(xfer_blocks),
        inline_tiny=float(inline_tiny_count),
        detached_tiny=float(detached_tiny_count),
        lock_ops=float(lock_ops),
        wake_ops=float(wake_ops),
        skipped_wakes=float(skipped_wakes),
        alloc_count=float(alloc_count),
        extra_allocs=float(max(0, alloc_count - p_n)),
        peak_live_buffers=float(peak_live_buffers),
        peak_pending_mib=peak_pending_bytes / (1024 * 1024),
        peak_live_mib=peak_live_bytes / (1024 * 1024),
        total_pre_cap_mib=total_pre_cap_mib,
        plan_steal_count=float(plan_steal_count),
    )


def price_result(sim: Dict[str, float], band: str, eff_cores: float = 10.0) -> Dict[str, float]:
    c = COST_BANDS[band]
    xfer_core_ms = (sim["xfer_mib"] * 1024 * 1024 / 64.0) * c["c_xfer_ns"] / 1e6
    rfo_core_ms = (sim["rfo_mib"] * 1024 * 1024 / 64.0) * c["c_rfo_ns"] / 1e6
    # Locks are serialized on one Mutex; charge 50% wall factor (overlap with non-lock phases) or 100% conservative in high.
    lock_serial_frac = 0.5 if band == "low" else (0.75 if band == "mid" else 1.0)
    lock_wall_ms = sim["lock_ops"] * c["c_lock_us"] / 1e3 * lock_serial_frac
    wake_core_ms = sim["wake_ops"] * c["c_wake_us"] / 1e3
    alloc_core_ms = sim["extra_allocs"] * c["c_alloc_us"] / 1e3
    excess_mib = max(0.0, sim["peak_live_mib"] - 10.0)
    l3_tax_ms = sim["raw_decode_ms"] * c["c_l3_pct_per_mib"] * excess_mib
    # Ring-bus transfer/RFO/alloc amortize across cores; wake partially amortizes across helpers.
    overhead_wall_ms = (xfer_core_ms + rfo_core_ms + alloc_core_ms) / eff_cores + wake_core_ms / 4.0 + lock_wall_ms + l3_tax_ms
    total_wall_ms = sim["raw_decode_ms"] + c["t_fixed_ms"] + overhead_wall_ms
    return dict(
        band=band,
        raw_decode_ms=sim["raw_decode_ms"],
        t_fixed_ms=c["t_fixed_ms"],
        xfer_core_ms=xfer_core_ms,
        rfo_core_ms=rfo_core_ms,
        lock_wall_ms=lock_wall_ms,
        wake_core_ms=wake_core_ms,
        alloc_core_ms=alloc_core_ms,
        l3_tax_ms=l3_tax_ms,
        overhead_wall_ms=overhead_wall_ms,
        total_wall_ms=total_wall_ms,
    )


def find_e_smt_threshold(blocks: List[Block], base_cfg: SimConfig, band: str, target_ms: float) -> Optional[float]:
    # Sweep E_smt from 0.90 to 2.00 (symmetric beta_p = beta_f = 2 / E_smt).
    lo, hi = 0.90, 2.00
    def eval_e(e: float) -> float:
        beta = 2.0 / e
        cfg = SimConfig(**{**base_cfg.__dict__, "beta_p": beta, "beta_f": beta})
        return price_result(simulate(blocks, cfg), band)["total_wall_ms"]
    if eval_e(hi) > target_ms:
        return None
    if eval_e(lo) <= target_ms:
        return lo
    for _ in range(18):
        mid = 0.5 * (lo + hi)
        if eval_e(mid) <= target_ms:
            hi = mid
        else:
            lo = mid
    return hi


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", type=Path, default=None)
    ap.add_argument("--csv", type=Path, default=None)
    ap.add_argument("--out", type=Path, default=None)
    args = ap.parse_args()

    raw_blocks = load_blocks(args.repo, args.csv)
    results = {}

    print("=== 1. Backpressure & Ownership Comparison (B_66_34, beta_P=beta_F=1.25 -> E_smt=1.60) ===")
    print("Note: PLAN_I9.md's alpha_smt=1.25x ONLY slowed Plan (leaving Finish free!) — that equals E_smt=1.80, NOT 1.25.")
    print("      Here beta_P=beta_F=1.25 gives symmetric E_smt = 1/1.25 + 1/1.25 = 1.60.")
    b_blocks = scale_blocks(raw_blocks, *SCENARIOS["B_66_34"])

    configs = [
        ("orig_w40_global_fifo_2lock", SimConfig(f_workers=6, policy="elastic", bp_mode="block_window", w_blk=40, topology="global_fifo", piggyback=False, waiter_guard=False, beta_p=1.25, beta_f=1.25)),
        ("orig_w40_global_lifo_2lock", SimConfig(f_workers=6, policy="elastic", bp_mode="block_window", w_blk=40, topology="global_lifo", piggyback=False, waiter_guard=False, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_lifo_pb_wg",       SimConfig(f_workers=6, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="global_lifo", piggyback=True, waiter_guard=True, beta_p=1.25, beta_f=1.25)),
        ("bp_byte4M_sib_pb_wg",        SimConfig(f_workers=6, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=4<<20, topology="sibling_local", piggyback=True, waiter_guard=True, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_sib_pb_wg",        SimConfig(f_workers=6, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="sibling_local", piggyback=True, waiter_guard=True, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_sib_det4K_6F",     SimConfig(f_workers=6, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="sibling_local", piggyback=True, waiter_guard=True, detach_tiny_bytes=4096, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_sib_batch_6F",     SimConfig(f_workers=6, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="sibling_local", piggyback=True, waiter_guard=True, detach_tiny_bytes=4096, batch_peel=True, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_sib_10F_tiny4K",   SimConfig(f_workers=10, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="sibling_local", piggyback=True, waiter_guard=True, inline_tiny_bytes=4096, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_sib_10F_det4K",    SimConfig(f_workers=10, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="sibling_local", piggyback=True, waiter_guard=True, detach_tiny_bytes=4096, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_sib_10F_batch",    SimConfig(f_workers=10, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="sibling_local", piggyback=True, waiter_guard=True, detach_tiny_bytes=4096, batch_peel=True, beta_p=1.25, beta_f=1.25)),
        ("bp_byte4M_sib_strict_6F",    SimConfig(f_workers=6, policy="strict", bp_mode="byte_cap", w_blk=64, w_bytes=4<<20, topology="sibling_local", piggyback=True, waiter_guard=True, beta_p=1.25, beta_f=1.25)),
        ("bp_byte6M_sib_tailstop_6F",  SimConfig(f_workers=6, policy="tail_stop", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20, topology="sibling_local", piggyback=True, waiter_guard=True, beta_p=1.25, beta_f=1.25)),
        ("bp_w16_sib_pb_wg_6F",        SimConfig(f_workers=6, policy="elastic", bp_mode="block_window", w_blk=16, topology="sibling_local", piggyback=True, waiter_guard=True, beta_p=1.25, beta_f=1.25)),
        ("bp_w24_sib_pb_wg_6F",        SimConfig(f_workers=6, policy="elastic", bp_mode="block_window", w_blk=24, topology="sibling_local", piggyback=True, waiter_guard=True, beta_p=1.25, beta_f=1.25)),
    ]
    tbl1 = []
    print(f"{'name':28s} {'raw':>6s} {'mid':>6s} {'ovh':>5s} {'xferM':>6s} {'rfoM':>6s} {'locks':>5s} {'wakes':>5s} {'allc':>4s} {'pkB':>3s} {'preM':>5s} {'pkLM':>5s} {'detT':>4s} {'tail':>5s}")
    for name, cfg in configs:
        sim = simulate(b_blocks, cfg)
        pr_m = price_result(sim, "mid")
        pr_l = price_result(sim, "low")
        pr_h = price_result(sim, "high")
        tbl1.append(dict(name=name, cfg=cfg.__dict__, sim=sim, low=pr_l, mid=pr_m, high=pr_h))
        print(f"{name:28s} {sim['raw_decode_ms']:6.1f} {pr_m['total_wall_ms']:6.1f} {pr_m['overhead_wall_ms']:5.2f} "
              f"{sim['xfer_mib']:6.1f} {sim['rfo_mib']:6.1f} {int(sim['lock_ops']):5d} {int(sim['wake_ops']):5d} "
              f"{int(sim['alloc_count']):4d} {int(sim['peak_live_buffers']):3d} {sim['total_pre_cap_mib']:5.1f} "
              f"{sim['peak_live_mib']:5.1f} {int(sim['detached_tiny']):4d} {sim['tail_drain_ms']:5.2f}")
    results["design_comparison_b_beta125"] = tbl1

    print("\n=== 2. Falsification Frontier: Min Required Aggregate SMT Efficiency E_smt* (beta_P = beta_F = 2/E_smt) ===")
    print(f"{'scenario':12s} {'F':>2s} {'topo':14s} {'band':4s} {'BE(125.8)':>10s} {'2%(123.3)':>10s} {'5%(119.5)':>10s} {'wall@1.25':>10s} {'wall@1.40':>10s} {'wall@1.60':>10s}")
    tbl2 = []
    for scen, (pm, fm) in SCENARIOS.items():
        sb = scale_blocks(raw_blocks, pm, fm)
        for f_w in [4, 6, 8, 10]:
            for topo in ["global_lifo", "sibling_local"]:
                bc = SimConfig(f_workers=f_w, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20,
                               topology=topo, piggyback=True, waiter_guard=True, inline_tiny_bytes=4096)
                for band in ["mid"]:
                    e_be = find_e_smt_threshold(sb, bc, band, BASE_I9_WALL_MS)
                    e_2 = find_e_smt_threshold(sb, bc, band, TARGET_FOLLOWUP_MS)
                    e_5 = find_e_smt_threshold(sb, bc, band, TARGET_PROMOTE_MS)
                    w125 = price_result(simulate(sb, SimConfig(**{**bc.__dict__, "beta_p": 2/1.25, "beta_f": 2/1.25})), band)["total_wall_ms"]
                    w140 = price_result(simulate(sb, SimConfig(**{**bc.__dict__, "beta_p": 2/1.40, "beta_f": 2/1.40})), band)["total_wall_ms"]
                    w160 = price_result(simulate(sb, SimConfig(**{**bc.__dict__, "beta_p": 2/1.60, "beta_f": 2/1.60})), band)["total_wall_ms"]
                    row = dict(scenario=scen, F=f_w, topology=topo, band=band,
                               e_be=e_be, e_2pct=e_2, e_5pct=e_5, w125=w125, w140=w140, w160=w160)
                    tbl2.append(row)
                    fmt = lambda x: f"{x:.3f}" if x is not None else ">2.00"
                    print(f"{scen:12s} {f_w:2d} {topo:14s} {band:4s} {fmt(e_be):>10s} {fmt(e_2):>10s} {fmt(e_5):>10s} {w125:10.1f} {w140:10.1f} {w160:10.1f}")
    results["falsification_frontier_mid"] = tbl2

    print("\n=== 3. Asymmetric SMT Contention Sensitivity (V0533_64_36 & B_66_34, 10P+6F vs 10P+10F, sibling_local, mid band) ===")
    tbl3 = []
    print(f"{'scenario':12s} {'F':>2s} {'beta_P':>6s} {'beta_F':>6s} {'E_smt':>6s} {'raw':>6s} {'ovh':>5s} {'total':>6s} {'vs125.8':>8s}")
    for scen in ["V0533_64_36", "B_66_34"]:
        sb = scale_blocks(raw_blocks, *SCENARIOS[scen])
        for f_w in [6, 10]:
            for bp, bf in [(1.10, 1.40), (1.15, 1.60), (1.20, 1.80), (1.25, 2.00), (1.12, 1.80), (1.30, 1.50), (1.08, 2.50)]:
                e = 1.0/bp + 1.0/bf
                cfg = SimConfig(f_workers=f_w, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20,
                                topology="sibling_local", piggyback=True, waiter_guard=True, inline_tiny_bytes=4096,
                                beta_p=bp, beta_f=bf)
                sim = simulate(sb, cfg)
                pr = price_result(sim, "mid")
                tbl3.append(dict(scenario=scen, F=f_w, beta_p=bp, beta_f=bf, e_smt=e, sim=sim, mid=pr))
                print(f"{scen:12s} {f_w:2d} {bp:6.2f} {bf:6.2f} {e:6.3f} {sim['raw_decode_ms']:6.1f} {pr['overhead_wall_ms']:5.2f} {pr['total_wall_ms']:6.1f} {pr['total_wall_ms']/BASE_I9_WALL_MS:8.3f}x")
    results["asymmetric_smt"] = tbl3

    print("\n=== 4. Low/Mid/High Cost Band Uncertainty (10P+10F sibling_local vs 10P+6F global_lifo, V0533_64_36) ===")
    tbl4 = []
    sb_v = scale_blocks(raw_blocks, *SCENARIOS["V0533_64_36"])
    for label, f_w, topo, pb, wg, bp_m, wb, wby in [
        ("orig_6F_w40_fifo", 6, "global_fifo", False, False, "block_window", 40, 0),
        ("bp_6F_6M_sib",     6, "sibling_local", True, True, "byte_cap", 64, 6<<20),
        ("bp_10F_6M_sib",   10, "sibling_local", True, True, "byte_cap", 64, 6<<20),
    ]:
        for e_smt in [1.20, 1.30, 1.40, 1.60]:
            beta = 2.0 / e_smt
            cfg = SimConfig(f_workers=f_w, policy="elastic", bp_mode=bp_m, w_blk=wb, w_bytes=wby,
                            topology=topo, piggyback=pb, waiter_guard=wg, inline_tiny_bytes=(4096 if pb else 0),
                            beta_p=beta, beta_f=beta)
            sim = simulate(sb_v, cfg)
            lo = price_result(sim, "low")["total_wall_ms"]
            mi = price_result(sim, "mid")["total_wall_ms"]
            hi = price_result(sim, "high")["total_wall_ms"]
            tbl4.append(dict(label=label, e_smt=e_smt, low=lo, mid=mi, high=hi, xfer_mib=sim["xfer_mib"], rfo_mib=sim["rfo_mib"]))
            print(f"{label:18s} E={e_smt:.2f}  low={lo:6.1f}  mid={mi:6.1f}  high={hi:6.1f}  xfer={sim['xfer_mib']:5.1f}MiB rfo={sim['rfo_mib']:5.1f}MiB")
    results["cost_bands_v0533"] = tbl4

    print("\n=== 5. Unpinned CFS Mis-Pairing Penalty (Plan+Plan on one core, B_66_34, 10P+6F, beta_P=1.15, beta_F=1.60 [E=1.495]) ===")
    tbl5 = []
    for p_mis in [0.0, 0.1, 0.2, 0.3, 0.5]:
        cfg = SimConfig(f_workers=6, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=6<<20,
                        topology="global_lifo", piggyback=True, waiter_guard=True, inline_tiny_bytes=4096,
                        beta_p=1.15, beta_f=1.60, p_mis=p_mis, beta_pp=1.80)
        sim = simulate(b_blocks, cfg)
        pr = price_result(sim, "mid")
        tbl5.append(dict(p_mis=p_mis, total_wall_ms=pr["total_wall_ms"], ratio=pr["total_wall_ms"]/BASE_I9_WALL_MS))
        print(f"p_mis={p_mis:.1f}  raw={sim['raw_decode_ms']:6.1f}  total={pr['total_wall_ms']:6.1f}  ratio={pr['total_wall_ms']/BASE_I9_WALL_MS:.3f}x")
    results["cfs_mispairing"] = tbl5

    print("\n=== 6. Byte-Budget Sweep (B_66_34, 10P+10F sibling_local, beta_P=1.15, beta_F=1.60) ===")
    tbl6 = []
    for wb_mib in [1, 2, 3, 4, 6, 8, 12, 16]:
        cfg = SimConfig(f_workers=10, policy="elastic", bp_mode="byte_cap", w_blk=64, w_bytes=wb_mib<<20,
                        topology="sibling_local", piggyback=True, waiter_guard=True, inline_tiny_bytes=4096,
                        beta_p=1.15, beta_f=1.60)
        sim = simulate(b_blocks, cfg)
        pr = price_result(sim, "mid")
        tbl6.append(dict(w_bytes_mib=wb_mib, sim=sim, mid=pr))
        print(f"W={wb_mib:2d}MiB  raw={sim['raw_decode_ms']:5.1f}  mid={pr['total_wall_ms']:5.1f}  pkB={int(sim['peak_live_buffers']):2d}  "
              f"alloc={int(sim['alloc_count']):2d}  preM={sim['total_pre_cap_mib']:4.1f}  pkPend={sim['peak_pending_mib']:4.2f}  "
              f"pkLive={sim['peak_live_mib']:4.2f}  steal={int(sim['plan_steal_count']):3d}  l3tax={pr['l3_tax_ms']:4.2f}")
    results["byte_budget_sweep"] = tbl6

    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(results, indent=2))
        print(f"\nwrote {args.out}")


if __name__ == "__main__":
    main()
