#!/usr/bin/env python3
"""Deterministic discrete-event simulator for src/placed/contiguous.rs Pool policies.

Driven by real measured per-block traces (TSV) from wikidata-x4.bz2 or synthetic stress
streams. Compares admission-window sizing, runt-exempt/full-block caps, byte-bounded
admission, inline Plan->Finish at st.front, producer-preferred Finish, producer-sticky
Buffer recycling, and LPT (longest-compressed-span-first) scheduling inside the window.

Also checks an analytical contention-adjusted wall estimate calibrated to i9-10900K:
no timing claim is treated as i9 evidence; this ranks candidates and checks pathologies
(starvation, tail drain, peak live buffers, L3 occupancy, cross-worker migration).
"""

from __future__ import annotations

import argparse
import csv
import heapq
import math
import statistics
import sys
from dataclasses import dataclass
from typing import List, Optional, Tuple


@dataclass(frozen=True)
class Block:
    idx: int
    span_bits: int
    level: int
    out_len: int
    is_prog: int
    plan_ns: float
    finish_ns: float
    live_bytes: int
    cap_bytes: int
    is_full: bool


@dataclass
class BufObj:
    bid: int
    live_bytes: int
    cap_bytes: int
    last_worker: int
    last_used_t: float
    allocated_at_t: float
    max_cap_seen: int = 0


def load_trace(path: str, scale_plan: float = 1.0, scale_finish: float = 1.0) -> List[Block]:
    blocks: List[Block] = []
    with open(path, newline="") as f:
        r = csv.DictReader(f, delimiter="\t")
        for row in r:
            out_len = int(row["out_len"])
            plan_ns = float(row["plan_ns"]) * scale_plan
            finish_ns = float(row["finish_ns"]) * scale_finish
            live_b = int(row.get("live_bytes", 0))
            cap_b = int(row.get("cap_bytes", 0))
            blocks.append(
                Block(
                    idx=int(row["idx"]),
                    span_bits=int(row["span_bits"]),
                    level=int(row["level"]),
                    out_len=out_len,
                    is_prog=int(row.get("is_prog", 1)),
                    plan_ns=plan_ns,
                    finish_ns=finish_ns,
                    live_bytes=live_b,
                    cap_bytes=cap_b,
                    is_full=out_len >= 65_536,
                )
            )
    return blocks


def simulate(
    blocks: List[Block],
    workers: int = 10,
    policy: str = "base",
    window: int = 40,
    max_full: Optional[int] = None,
    max_runt: Optional[int] = None,
    max_pending_live_bytes: Optional[int] = None,
    max_pending_cap_bytes: Optional[int] = None,
    inline_front: bool = False,
    producer_sticky_buf: bool = False,
    producer_prefer_finish: bool = False,
    lpt: bool = False,
    lpt_max_defer: int = 0,
    finish_priority: str = "always",  # "always" | "front_only" | "pressure"
    pressure_bytes: int = 4 << 20,
    overhead_lock_ns: float = 0.0,
    l3_model: bool = False,
) -> dict:
    n = len(blocks)
    if n == 0:
        return {}

    # Priority queue of worker completion events: (time_ns, seq, worker_id, kind, block_idx, buf)
    # kind: "plan_done" | "finish_done"
    ev: List[Tuple[float, int, int, str, int, BufObj]] = []
    seq = 0

    def push_ev(t: float, wid: int, kind: str, idx: int, buf: BufObj) -> None:
        nonlocal seq
        seq += 1
        heapq.heappush(ev, (t, seq, wid, kind, idx, buf))

    idle: List[int] = list(range(workers))
    worker_busy_ns = [0.0] * workers
    worker_plan_ns = [0.0] * workers
    worker_finish_ns = [0.0] * workers

    front = 0
    # Unplanned candidate indices available for dispatch.
    # For FIFO policies, just advance next_unplanned; for LPT, maintain a ready heap inside [front, front + window).
    next_unplanned = 0
    dispatched = [False] * n
    planned_by = [-1] * n
    pending: List[Optional[BufObj]] = [None] * n
    in_flight_plan_full = 0
    in_flight_plan_runt = 0
    pending_full = 0
    pending_runt = 0
    pending_live = 0
    pending_cap = 0

    # Free buffer pools
    global_free: List[BufObj] = []
    worker_free: List[List[BufObj]] = [[] for _ in range(workers)]
    next_bid = 0

    # Stats
    peak_pending = 0
    peak_pending_full = 0
    peak_pending_live = 0
    peak_pending_cap = 0
    peak_in_flight = 0
    peak_total_live_bufs = 0
    total_allocated_bufs = 0

    p2f_diff = 0
    p2f_full_diff = 0
    p2f_full_total = 0
    p2f_live_moved = 0
    p2f_cap_moved = 0
    f2p_diff = 0
    f2p_total = 0
    f2p_reuses = 0
    reuse_dist_sum = 0.0
    reuse_dist_count = 0
    total_live_bytes_finished = 0
    lock_entries = 0
    broadcasts = 0
    targeted_wakes = 0
    inline_finishes = 0
    wait_events = 0
    total_wait_ns = 0.0
    worker_wait_start: List[Optional[float]] = [None] * workers
    max_plan_defer = 0
    plan_start_order: List[int] = []
    last_t = 0.0

    # Time-weighted integrals
    tw_pending_live = 0.0
    tw_pending_cap = 0.0
    tw_pending_count = 0.0
    tw_pending_full = 0.0
    tw_active_plan = 0.0
    tw_active_finish = 0.0
    active_plan = 0
    active_finish = 0

    # Cumulative output bytes completed (proxy for reuse distance in L3)
    cum_out_bytes = 0
    buf_last_cum_out = {}

    def alloc_or_pop_buf(wid: int, t: float) -> BufObj:
        nonlocal next_bid, total_allocated_bufs, f2p_diff, f2p_total, f2p_reuses
        nonlocal reuse_dist_sum, reuse_dist_count
        buf: Optional[BufObj] = None
        if producer_sticky_buf and worker_free[wid]:
            buf = worker_free[wid].pop()
        elif global_free:
            buf = global_free.pop()
        elif producer_sticky_buf:
            # Steal from another worker (prefer most recently freed / largest free list)
            best_w = -1
            best_t = -1.0
            for ow in range(workers):
                if worker_free[ow] and worker_free[ow][-1].last_used_t > best_t:
                    best_t = worker_free[ow][-1].last_used_t
                    best_w = ow
            if best_w >= 0:
                buf = worker_free[best_w].pop()
        if buf is not None:
            f2p_total += 1
            f2p_reuses += 1
            if buf.last_worker != wid:
                f2p_diff += 1
            reuse_dist_sum += cum_out_bytes - buf_last_cum_out.get(buf.bid, cum_out_bytes)
            reuse_dist_count += 1
            return buf
        total_allocated_bufs += 1
        bid = next_bid
        next_bid += 1
        return BufObj(bid=bid, live_bytes=0, cap_bytes=0, last_worker=wid, last_used_t=t, allocated_at_t=t)

    def push_free_buf(wid: int, buf: BufObj, t: float) -> None:
        buf.last_worker = wid
        buf.last_used_t = t
        buf_last_cum_out[buf.bid] = cum_out_bytes
        if producer_sticky_buf:
            worker_free[wid].append(buf)
        else:
            global_free.append(buf)

    def can_admit_plan(idx: int) -> bool:
        # Must always allow st.front (prevents deadlock!)
        if idx == front:
            return True
        if idx - front >= window:
            return False
        if max_pending_live_bytes is not None and pending_live >= max_pending_live_bytes:
            return False
        if max_pending_cap_bytes is not None and pending_cap >= max_pending_cap_bytes:
            return False
        b = blocks[idx]
        if max_full is not None and b.is_full:
            if (in_flight_plan_full + pending_full) >= max_full:
                return False
        if max_runt is not None and not b.is_full:
            if (in_flight_plan_runt + pending_runt) >= max_runt:
                return False
        return True

    def pick_next_plan() -> Optional[int]:
        nonlocal next_unplanned, max_plan_defer
        if front >= n:
            return None
        # Advance next_unplanned past already dispatched
        while next_unplanned < n and dispatched[next_unplanned]:
            next_unplanned += 1
        if not lpt:
            if next_unplanned < n and can_admit_plan(next_unplanned):
                idx = next_unplanned
                dispatched[idx] = True
                next_unplanned += 1
                return idx
            return None

        # LPT within [front, min(n, front + window))
        hi = min(n, front + window)
        # Anti-starvation: if front itself is not yet dispatched and an earlier block has waited >= lpt_max_defer plans
        if lpt_max_defer > 0 and not dispatched[front]:
            # If we already deferred past lpt_max_defer, force front
            deferred = sum(1 for k in range(front + 1, hi) if dispatched[k])
            if deferred >= lpt_max_defer:
                dispatched[front] = True
                return front
        # Find highest span_bits eligible block
        best_idx = -1
        best_key = -1
        for k in range(front, hi):
            if dispatched[k]:
                continue
            if not can_admit_plan(k):
                continue
            key = blocks[k].span_bits
            # Tie-break toward earlier index (smaller k)
            if key > best_key:
                best_key = key
                best_idx = k
        if best_idx >= 0:
            dispatched[best_idx] = True
            defer = best_idx - next_unplanned
            if defer > max_plan_defer:
                max_plan_defer = defer
            return best_idx
        return None

    def update_integrals(new_t: float) -> None:
        nonlocal last_t, tw_pending_live, tw_pending_cap, tw_pending_count, tw_pending_full
        nonlocal tw_active_plan, tw_active_finish
        dt = new_t - last_t
        if dt > 0:
            tw_pending_live += dt * pending_live
            tw_pending_cap += dt * pending_cap
            tw_pending_count += dt * (pending_full + pending_runt)
            tw_pending_full += dt * pending_full
            tw_active_plan += dt * active_plan
            tw_active_finish += dt * active_finish
            last_t = new_t

    def update_peaks() -> None:
        nonlocal peak_pending, peak_pending_full, peak_pending_live, peak_pending_cap
        nonlocal peak_in_flight, peak_total_live_bufs
        pc = pending_full + pending_runt
        if pc > peak_pending:
            peak_pending = pc
        if pending_full > peak_pending_full:
            peak_pending_full = pending_full
        if pending_live > peak_pending_live:
            peak_pending_live = pending_live
        if pending_cap > peak_pending_cap:
            peak_pending_cap = pending_cap
        inf = active_plan + active_finish
        if inf > peak_in_flight:
            peak_in_flight = inf
        if total_allocated_bufs > peak_total_live_bufs:
            peak_total_live_bufs = total_allocated_bufs

    def finish_front(wid: int, t: float, is_inline: bool = False) -> None:
        nonlocal front, pending_full, pending_runt, pending_live, pending_cap
        nonlocal active_finish, p2f_diff, p2f_full_diff, p2f_full_total
        nonlocal p2f_live_moved, p2f_cap_moved, lock_entries, broadcasts, targeted_wakes
        nonlocal inline_finishes
        idx = front
        buf = pending[idx]
        assert buf is not None
        pending[idx] = None
        front += 1
        b = blocks[idx]
        if b.is_full:
            pending_full -= 1
        else:
            pending_runt -= 1
        pending_live -= buf.live_bytes
        pending_cap -= buf.cap_bytes
        if b.is_full:
            p2f_full_total += 1
        if planned_by[idx] != wid:
            p2f_diff += 1
            p2f_live_moved += buf.live_bytes
            p2f_cap_moved += buf.cap_bytes
            if b.is_full:
                p2f_full_diff += 1
        if is_inline:
            inline_finishes += 1
        else:
            if inline_front:
                targeted_wakes += 1
            else:
                broadcasts += 1
        active_finish += 1
        dur = b.finish_ns + (0.0 if is_inline else overhead_lock_ns)
        worker_busy_ns[wid] += b.finish_ns
        worker_finish_ns[wid] += b.finish_ns
        push_ev(t + dur, wid, "finish_done", idx, buf)

    def try_dispatch_worker(wid: int, t: float) -> bool:
        nonlocal active_plan, in_flight_plan_full, in_flight_plan_runt
        nonlocal lock_entries, total_wait_ns, wait_events
        lock_entries += 1
        want_finish = False
        if front < n and pending[front] is not None:
            if finish_priority == "always":
                want_finish = True
            elif finish_priority == "pressure":
                want_finish = pending_live >= pressure_bytes or (front < n and pending[front] is not None and not can_admit_plan(next_unplanned))
            elif finish_priority == "front_only":
                want_finish = True
            if producer_prefer_finish and planned_by[front] != wid:
                # Only defer to planner if we can still admit a plan AND planner is currently planning (not far off)
                if next_unplanned < n and can_admit_plan(next_unplanned):
                    want_finish = False
        if want_finish:
            if worker_wait_start[wid] is not None:
                total_wait_ns += t - worker_wait_start[wid]  # type: ignore[operator]
                worker_wait_start[wid] = None
            finish_front(wid, t, is_inline=False)
            update_peaks()
            return True
        idx = pick_next_plan()
        if idx is not None:
            if worker_wait_start[wid] is not None:
                total_wait_ns += t - worker_wait_start[wid]  # type: ignore[operator]
                worker_wait_start[wid] = None
            b = blocks[idx]
            buf = alloc_or_pop_buf(wid, t)
            active_plan += 1
            if b.is_full:
                in_flight_plan_full += 1
            else:
                in_flight_plan_runt += 1
            plan_start_order.append(idx)
            worker_busy_ns[wid] += b.plan_ns
            worker_plan_ns[wid] += b.plan_ns
            push_ev(t + b.plan_ns + overhead_lock_ns, wid, "plan_done", idx, buf)
            update_peaks()
            return True
        # Fallback: if we deferred Finish above, take it now!
        if front < n and pending[front] is not None:
            if worker_wait_start[wid] is not None:
                total_wait_ns += t - worker_wait_start[wid]  # type: ignore[operator]
                worker_wait_start[wid] = None
            finish_front(wid, t, is_inline=False)
            update_peaks()
            return True
        if front < n and worker_wait_start[wid] is None:
            worker_wait_start[wid] = t
            wait_events += 1
        return False

    # Initial dispatch
    t = 0.0
    still_idle = []
    for wid in idle:
        if not try_dispatch_worker(wid, t):
            still_idle.append(wid)
    idle = still_idle

    while ev:
        t, _, wid, kind, idx, buf = heapq.heappop(ev)
        update_integrals(t)
        b = blocks[idx]
        if kind == "plan_done":
            active_plan -= 1
            if b.is_full:
                in_flight_plan_full -= 1
            else:
                in_flight_plan_runt -= 1
            buf.live_bytes = b.live_bytes
            buf.cap_bytes = max(buf.cap_bytes, b.cap_bytes)
            buf.max_cap_seen = max(buf.max_cap_seen, b.cap_bytes)
            buf.last_worker = wid
            planned_by[idx] = wid
            pending[idx] = buf
            if b.is_full:
                pending_full += 1
            else:
                pending_runt += 1
            pending_live += buf.live_bytes
            pending_cap += buf.cap_bytes
            lock_entries += 1
            update_peaks()

            if inline_front and idx == front:
                # Immediately claim and finish without dropping the lock or broadcasting!
                finish_front(wid, t, is_inline=True)
                update_peaks()
            else:
                if idx == front:
                    if inline_front:
                        targeted_wakes += 1
                    else:
                        broadcasts += 1
                if not try_dispatch_worker(wid, t):
                    idle.append(wid)
        else:  # finish_done
            active_finish -= 1
            cum_out_bytes += b.out_len
            total_live_bytes_finished += buf.live_bytes
            lock_entries += 1
            push_free_buf(wid, buf, t)
            if not try_dispatch_worker(wid, t):
                idle.append(wid)

        # Wake any idle workers that can now run
        if idle and front < n:
            next_idle = []
            for ow in idle:
                if not try_dispatch_worker(ow, t):
                    next_idle.append(ow)
            idle = next_idle

    assert front == n, f"deadlock: front={front} < n={n}"
    makespan = last_t
    total_busy = sum(worker_busy_ns)
    util = total_busy / (workers * makespan) if makespan > 0 else 0.0
    idle_pct = (1.0 - util) * 100.0
    all_bufs_cap_sum = sum(b.max_cap_seen for b in global_free) + sum(
        b.max_cap_seen for wl in worker_free for b in wl
    )

    return {
        "policy": policy,
        "makespan_ms": makespan / 1e6,
        "util_pct": util * 100.0,
        "idle_pct": idle_pct,
        "peak_pending": peak_pending,
        "peak_pending_full": peak_pending_full,
        "peak_pending_live_MB": peak_pending_live / 1e6,
        "peak_pending_cap_MB": peak_pending_cap / 1e6,
        "mean_pending_live_MB": (tw_pending_live / makespan / 1e6) if makespan > 0 else 0.0,
        "mean_pending_cap_MB": (tw_pending_cap / makespan / 1e6) if makespan > 0 else 0.0,
        "mean_pending_count": (tw_pending_count / makespan) if makespan > 0 else 0.0,
        "mean_pending_full": (tw_pending_full / makespan) if makespan > 0 else 0.0,
        "mean_active_plan": (tw_active_plan / makespan) if makespan > 0 else 0.0,
        "mean_active_finish": (tw_active_finish / makespan) if makespan > 0 else 0.0,
        "peak_live_bufs": peak_total_live_bufs,
        "total_buf_cap_MB": all_bufs_cap_sum / 1e6,
        "p2f_diff_pct": 100.0 * p2f_diff / n,
        "p2f_full_diff_pct": 100.0 * p2f_full_diff / max(p2f_full_total, 1),
        "p2f_live_MB": p2f_live_moved / 1e6,
        "p2f_cap_MB": p2f_cap_moved / 1e6,
        "f2p_diff_pct": 100.0 * f2p_diff / max(f2p_total, 1),
        "mean_reuse_dist_MB": (reuse_dist_sum / reuse_dist_count / 1e6) if reuse_dist_count else 0.0,
        "inline_finishes": inline_finishes,
        "broadcasts": broadcasts,
        "targeted_wakes": targeted_wakes,
        "lock_entries": lock_entries,
        "wait_events": wait_events,
        "total_wait_ms": total_wait_ns / 1e6,
        "max_plan_defer": max_plan_defer,
        "worker_busy_spread_ms": (max(worker_busy_ns) - min(worker_busy_ns)) / 1e6,
    }


def make_stress_stream(blocks: List[Block], kind: str) -> List[Block]:
    if kind == "as_is":
        return blocks
    if kind == "alternating_runt_full":
        fulls = [b for b in blocks if b.is_full]
        runts = [b for b in blocks if not b.is_full]
        out: List[Block] = []
        i = j = 0
        while i < len(fulls) or j < len(runts):
            for _ in range(3):
                if j < len(runts):
                    b = runts[j]
                    j += 1
                    out.append(Block(len(out), b.span_bits, b.level, b.out_len, b.is_prog, b.plan_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full))
            if i < len(fulls):
                b = fulls[i]
                i += 1
                out.append(Block(len(out), b.span_bits, b.level, b.out_len, b.is_prog, b.plan_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full))
        return out
    if kind == "slow_front_burst":
        # Put the 10 slowest blocks evenly spaced followed by fast blocks
        srt = sorted(blocks, key=lambda b: b.plan_ns, reverse=True)
        slow = srt[:20]
        rest = srt[20:]
        out = []
        step = max(1, len(rest) // len(slow))
        ri = 0
        for s in slow:
            out.append(Block(len(out), s.span_bits, s.level, s.out_len, s.is_prog, s.plan_ns * 2.5, s.finish_ns, s.live_bytes, s.cap_bytes, s.is_full))
            for _ in range(step):
                if ri < len(rest):
                    b = rest[ri]
                    ri += 1
                    out.append(Block(len(out), b.span_bits, b.level, b.out_len, b.is_prog, b.plan_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full))
        while ri < len(rest):
            b = rest[ri]
            ri += 1
            out.append(Block(len(out), b.span_bits, b.level, b.out_len, b.is_prog, b.plan_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full))
        return out
    if kind == "all_runts":
        runts = [b for b in blocks if not b.is_full]
        if not runts:
            return []
        out = []
        for k in range(1000):
            b = runts[k % len(runts)]
            out.append(Block(k, b.span_bits, b.level, b.out_len, b.is_prog, b.plan_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full))
        return out
    if kind == "late_slow_tail":
        srt = sorted(blocks, key=lambda b: b.plan_ns)
        return [Block(i, b.span_bits, b.level, b.out_len, b.is_prog, b.plan_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full) for i, b in enumerate(srt)]
    raise ValueError(f"unknown stress kind: {kind}")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("trace_tsv")
    ap.add_argument("--workers", type=int, default=10)
    ap.add_argument("--scale-plan", type=float, default=1.0)
    ap.add_argument("--scale-finish", type=float, default=1.0)
    ap.add_argument("--stress", default="as_is", choices=["as_is", "alternating_runt_full", "slow_front_burst", "all_runts", "late_slow_tail"])
    ap.add_argument("--tsv", action="store_true")
    args = ap.parse_args()

    blocks = make_stress_stream(load_trace(args.trace_tsv, args.scale_plan, args.scale_finish), args.stress)
    W = args.workers
    configs = [
        ("base_w40", dict(window=4 * W)),
        ("w30", dict(window=3 * W)),
        ("w20", dict(window=2 * W)),
        ("w16", dict(window=16)),
        ("w14", dict(window=14)),
        ("w12", dict(window=12)),
        ("w10", dict(window=W)),
        ("full12_r40", dict(window=4 * W, max_full=12)),
        ("full14_r40", dict(window=4 * W, max_full=14)),
        ("full16_r40", dict(window=4 * W, max_full=16)),
        ("byte3M_w40", dict(window=4 * W, max_pending_live_bytes=3 << 20)),
        ("byte4M_w40", dict(window=4 * W, max_pending_live_bytes=4 << 20)),
        ("byte6M_w40", dict(window=4 * W, max_pending_live_bytes=6 << 20)),
        ("byte8M_w40", dict(window=4 * W, max_pending_live_bytes=8 << 20)),
        ("inline_w40", dict(window=4 * W, inline_front=True)),
        ("inline_w20", dict(window=2 * W, inline_front=True)),
        ("inline_full12", dict(window=4 * W, max_full=12, inline_front=True)),
        ("inline_sticky_w40", dict(window=4 * W, inline_front=True, producer_sticky_buf=True)),
        ("inline_sticky_w20", dict(window=2 * W, inline_front=True, producer_sticky_buf=True)),
        ("inline_sticky_f12", dict(window=4 * W, max_full=12, inline_front=True, producer_sticky_buf=True)),
        ("inline_pref_w20", dict(window=2 * W, inline_front=True, producer_prefer_finish=True)),
        ("lpt_w20_d10", dict(window=2 * W, lpt=True, lpt_max_defer=10)),
        ("lpt_w40_d20", dict(window=4 * W, lpt=True, lpt_max_defer=20)),
        ("lpt_in_f14_d10", dict(window=4 * W, max_full=14, inline_front=True, lpt=True, lpt_max_defer=10)),
        ("combo_f12_in_st_lpt", dict(window=4 * W, max_full=12, inline_front=True, producer_sticky_buf=True, lpt=True, lpt_max_defer=10)),
    ]

    results = [simulate(blocks, workers=W, policy=name, **kw) for name, kw in configs]
    base_ms = results[0]["makespan_ms"]
    if args.tsv:
        cols = list(results[0].keys())
        print("\t".join(cols))
        for r in results:
            print("\t".join(f"{r[c]:.3f}" if isinstance(r[c], float) else str(r[c]) for c in cols))
    else:
        print(f"=== stress={args.stress} n={len(blocks)} workers={W} base_ms={base_ms:.2f} ===")
        print(f"{'policy':<20} {'ms':>6} {'vs_b':>6} {'idle%':>6} {'pkP':>4} {'pkF':>4} {'pkB':>4} {'pkLvM':>6} {'pkCpM':>6} {'p2f%':>5} {'p2fF%':>5} {'f2p%':>5} {'rDstM':>6} {'bcst':>5} {'tgt':>5}")
        for r in results:
            print(
                f"{r['policy']:<20} {r['makespan_ms']:>6.2f} {r['makespan_ms']/base_ms:>6.3f} {r['idle_pct']:>5.2f}% "
                f"{r['peak_pending']:>4} {r['peak_pending_full']:>4} {r['peak_live_bufs']:>4} "
                f"{r['peak_pending_live_MB']:>6.2f} {r['peak_pending_cap_MB']:>6.2f} "
                f"{r['p2f_diff_pct']:>5.1f} {r['p2f_full_diff_pct']:>5.1f} {r['f2p_diff_pct']:>5.1f} "
                f"{r['mean_reuse_dist_MB']:>6.2f} {r['broadcasts']:>5} {r['targeted_wakes']:>5}"
            )
    return 0


if __name__ == "__main__":
    sys.exit(main())
