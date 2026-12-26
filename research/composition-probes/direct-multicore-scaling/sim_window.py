#!/usr/bin/env python3
"""Exact discrete-event simulation of Pool::take in src/placed/contiguous.rs.

Compares:
  - baseline: shared pending, shared LIFO free, slot window = W
  - s1:       same-worker Plan->Finish fast path when i == front, sticky local_buf, slot window = W
  - s1_open:  s1 + pending cap counts Open/heavy blocks (bytes > 64 KiB) separately from tiny runts

Reports makespan, idle%, Plan->Finish cross-core bounce %, Finish->Plan cross-core bounce %,
peak_pending_slots, peak_pending_open, peak_pending_mb (with and without A2), and peak_live_buffers.
"""
import heapq
import json
import random
from dataclasses import dataclass
from typing import Optional

# Realistic Wikidata x4 block profile (from ten-worker-memory-traffic LEDGER & scheduling-and-strategy.json)
# Per x1 copy: 233 Open + 198 runts = 431 blocks (x4 = 1,724 blocks)
OPEN_CAP_BASE_MB = 0.78   # approx Buffer cap in base (with s.ll swap) — peak_pending 40 -> ~31-41 MB
OPEN_CAP_A2_MB = 0.56     # approx Buffer cap with A2
RUNT_CAP_BASE_MB = 0.90   # pre-A2, s.ll swap can give even small blocks 900 KiB cap
RUNT_CAP_A2_MB = 0.01     # post-A2, n <= 64 KiB copies instead of swapping


@dataclass
class Block:
    idx: int
    plan_ms: float
    finish_ms: float
    is_open: bool
    live_mb: float
    cap_base_mb: float
    cap_a2_mb: float


def make_wikidata_x4(seed: int = 42) -> list[Block]:
    rng = random.Random(seed)
    blocks = []
    # Reproduce open_min=0.66, open_med=1.02, open_mean=1.10, open_p90=1.49, open_max=1.94 (plan+finish)
    # Split ~68% plan, ~32% finish (from stage-counters: spell+rle1+crc ~32% of block)
    # Place runts interspersed like real Wikidata (~46% runts)
    for copy in range(4):
        for j in range(431):
            is_open = rng.random() < (233 / 431)
            if is_open:
                total = max(0.66, min(1.94, rng.lognormvariate(0.02, 0.215)))
                plan_ms = total * rng.uniform(0.63, 0.72)
                fin_ms = total - plan_ms
                blocks.append(Block(len(blocks), plan_ms, fin_ms, True, 0.25, OPEN_CAP_BASE_MB, OPEN_CAP_A2_MB))
            else:
                blocks.append(Block(len(blocks), 0.015, 0.003, False, 0.001, RUNT_CAP_BASE_MB, RUNT_CAP_A2_MB))
    return blocks


def make_slow_head(seed: int = 7) -> list[Block]:
    rng = random.Random(seed)
    blocks = []
    for i in range(4):
        # 1 slow fallback block (10 ms) followed by 40 runts then 40 Open blocks
        blocks.append(Block(len(blocks), 9.0, 1.0, True, 0.85, 0.90, 0.90))
        for _ in range(40):
            blocks.append(Block(len(blocks), 0.015, 0.003, False, 0.001, RUNT_CAP_BASE_MB, RUNT_CAP_A2_MB))
        for _ in range(40):
            t = max(0.66, min(1.94, rng.lognormvariate(0.02, 0.215)))
            blocks.append(Block(len(blocks), t * 0.68, t * 0.32, True, 0.25, OPEN_CAP_BASE_MB, OPEN_CAP_A2_MB))
    return blocks


def make_alternating(seed: int = 9) -> list[Block]:
    rng = random.Random(seed)
    blocks = []
    for i in range(400):
        if i % 2 == 0:
            blocks.append(Block(i, 1.9, 0.6, True, 0.30, OPEN_CAP_BASE_MB, OPEN_CAP_A2_MB))
        else:
            blocks.append(Block(i, 0.35, 0.15, True, 0.20, OPEN_CAP_BASE_MB, OPEN_CAP_A2_MB))
    return blocks


def make_wikidata_x1(seed: int = 42) -> list[Block]:
    return make_wikidata_x4(seed)[:431]


def simulate(
    blocks: list[Block],
    workers: int,
    window: int,
    s1: bool,
    open_window: Optional[int] = None,
) -> dict:
    n = len(blocks)
    # Events: (time, seq, kind, worker_id, block_idx, buf_id)
    # kind: "plan_done" or "finish_done"
    ev = []
    seq = 0
    next_idx = 0
    front = 0
    pending: dict[int, tuple[int, int]] = {}  # idx -> (plan_worker, buf_id)
    free: list[tuple[int, int]] = []  # (last_worker, buf_id)
    local_buf: list[Optional[tuple[int, int]]] = [None] * workers
    next_buf_id = 0
    busy = [False] * workers
    busy_time = [0.0] * workers
    last_change = [0.0] * workers
    pending_open = 0

    p2f_total = 0
    p2f_diff = 0
    f2p_total = 0
    f2p_diff = 0
    peak_pending = 0
    peak_pending_open = 0
    peak_pending_base_mb = 0.0
    peak_pending_a2_mb = 0.0
    pending_base_mb = 0.0
    pending_a2_mb = 0.0
    notify_all = 0
    notify_one = 0

    def alloc_buf(w: int) -> tuple[int, int]:
        nonlocal next_buf_id, f2p_total, f2p_diff
        if s1 and local_buf[w] is not None:
            lw, bid = local_buf[w]
            local_buf[w] = None
            f2p_total += 1
            if lw != w:
                f2p_diff += 1
            return (lw, bid)
        if free:
            lw, bid = free.pop()
            f2p_total += 1
            if lw != w:
                f2p_diff += 1
            return (lw, bid)
        bid = next_buf_id
        next_buf_id += 1
        return (w, bid)

    def can_admit(idx: int) -> bool:
        if idx >= n:
            return False
        if idx - front >= window:
            return False
        if open_window is not None and blocks[idx].is_open and pending_open >= open_window:
            return False
        return True

    def record_pending_peak():
        nonlocal peak_pending, peak_pending_open, peak_pending_base_mb, peak_pending_a2_mb
        peak_pending = max(peak_pending, len(pending))
        peak_pending_open = max(peak_pending_open, pending_open)
        peak_pending_base_mb = max(peak_pending_base_mb, pending_base_mb)
        peak_pending_a2_mb = max(peak_pending_a2_mb, pending_a2_mb)

    def assign(t: float, w: int):
        nonlocal next_idx, front, seq, p2f_total, p2f_diff, pending_open, pending_base_mb, pending_a2_mb, notify_all, notify_one
        if busy[w]:
            return
        if front < n and front in pending:
            pw, bid = pending.pop(front)
            b = blocks[front]
            if b.is_open:
                pending_open -= 1
            pending_base_mb -= b.cap_base_mb
            pending_a2_mb -= b.cap_a2_mb
            p2f_total += 1
            if pw != w:
                p2f_diff += 1
            idx = front
            front += 1
            if s1:
                notify_one += 1
            else:
                notify_all += 1
            busy[w] = True
            last_change[w] = t
            heapq.heappush(ev, (t + b.finish_ms, seq, "finish_done", w, idx, bid))
            seq += 1
            return
        if can_admit(next_idx):
            idx = next_idx
            next_idx += 1
            _, bid = alloc_buf(w)
            b = blocks[idx]
            busy[w] = True
            last_change[w] = t
            heapq.heappush(ev, (t + b.plan_ms, seq, "plan_done", w, idx, bid))
            seq += 1

    def wake_idle(t: float):
        for w in range(workers):
            if not busy[w]:
                assign(t, w)

    # Start all workers at t = 0
    for w in range(workers):
        assign(0.0, w)

    now = 0.0
    while ev:
        t, _, kind, w, idx, bid = heapq.heappop(ev)
        now = t
        busy_time[w] += t - last_change[w]
        busy[w] = False
        b = blocks[idx]
        if kind == "plan_done":
            if s1 and idx == front:
                # Same-worker fast path: bypass pending and wakeup entirely
                p2f_total += 1
                front += 1
                busy[w] = True
                last_change[w] = t
                heapq.heappush(ev, (t + b.finish_ms, seq, "finish_done", w, idx, bid))
                seq += 1
                # Next block may now be admissible
                wake_idle(t)
            else:
                pending[idx] = (w, bid)
                if b.is_open:
                    pending_open += 1
                pending_base_mb += b.cap_base_mb
                pending_a2_mb += b.cap_a2_mb
                record_pending_peak()
                if idx == front:
                    if s1:
                        notify_one += 1
                    else:
                        notify_all += 1
                assign(t, w)
                if idx == front:
                    wake_idle(t)
        else:  # finish_done
            if s1:
                if local_buf[w] is not None:
                    free.append(local_buf[w])
                local_buf[w] = (w, bid)
            else:
                free.append((w, bid))
            assign(t, w)
            wake_idle(t)

    assert front == n, f"deadlock: front={front} < n={n}"
    total_work = sum(b.plan_ms + b.finish_ms for b in blocks)
    ideal = total_work / workers
    idle_pct = 100.0 * (workers * now - sum(busy_time)) / (workers * now)
    return {
        "makespan_ms": round(now, 3),
        "ideal_ms": round(ideal, 3),
        "tail_ms": round(now - ideal, 3),
        "idle_pct": round(idle_pct, 2),
        "p2f_diff_pct": round(100.0 * p2f_diff / p2f_total, 1) if p2f_total else 0.0,
        "f2p_diff_pct": round(100.0 * f2p_diff / f2p_total, 1) if f2p_total else 0.0,
        "peak_pending": peak_pending,
        "peak_pending_open": peak_pending_open,
        "peak_pending_base_mb": round(peak_pending_base_mb, 2),
        "peak_pending_a2_mb": round(peak_pending_a2_mb, 2),
        "peak_live_bufs": next_buf_id,
        "notify_all": notify_all,
        "notify_one": notify_one,
    }


def main():
    workloads = {
        "wikidata_x4": make_wikidata_x4(),
        "wikidata_x1": make_wikidata_x1(),
        "slow_head": make_slow_head(),
        "alternating": make_alternating(),
    }
    print(f"{'workload':12s} {'arm':16s} {'W':>3s} {'ms':>7s} {'tail':>6s} {'idle%':>6s} {'p2f%':>6s} {'f2p%':>6s} {'pkP':>4s} {'pkO':>4s} {'baseMB':>7s} {'a2MB':>6s} {'bufs':>4s}")
    for wname, blocks in workloads.items():
        for arm, w, s1, ow in [
            ("base_w40", 40, False, None),
            ("base_w20", 20, False, None),
            ("s1_w40", 40, True, None),
            ("s1_w20", 20, True, None),
            ("s1_w15", 15, True, None),
            ("s1_w10", 10, True, None),
            ("s1_w60_ow16", 60, True, 16),
            ("s1_w60_ow12", 60, True, 12),
        ]:
            r = simulate(blocks, 10, w, s1, ow)
            print(
                f"{wname:12s} {arm:16s} {w:3d} {r['makespan_ms']:7.2f} {r['tail_ms']:6.2f} "
                f"{r['idle_pct']:6.2f} {r['p2f_diff_pct']:6.1f} {r['f2p_diff_pct']:6.1f} "
                f"{r['peak_pending']:4d} {r['peak_pending_open']:4d} {r['peak_pending_base_mb']:7.1f} "
                f"{r['peak_pending_a2_mb']:6.1f} {r['peak_live_bufs']:4d}"
            )
        print()


if __name__ == "__main__":
    main()
