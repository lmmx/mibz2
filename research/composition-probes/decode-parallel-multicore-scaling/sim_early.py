#!/usr/bin/env python3
"""Simulate C1 (early_len_direct_emit: publish exact length after edited_length,
peel dst[i] as soon as 0..i have lengths, run chase+emit inline on the SAME worker
with Decoder's own hot tape/slots/widths/long — bypassing pending/Buffer completely!)
and compare against base_w40, inline_sticky_w40, and w28 across real and stress traces.
"""

from __future__ import annotations
import csv, heapq, sys
from dataclasses import dataclass
from typing import List, Optional, Tuple


@dataclass(frozen=True)
class Block:
    idx: int
    span_bits: int
    out_len: int
    is_prog: int
    pre_edit_ns: float   # Huffman + MTF + Pass1 + induction + edited_length
    chase_ns: float      # chase_pages (only for Program blocks)
    finish_ns: float     # emit / copy + CRC
    live_bytes: int
    cap_bytes: int
    is_full: bool


def load(path: str, scale_plan: float = 0.65, scale_finish: float = 0.35, chase_frac: float = 0.25) -> List[Block]:
    out = []
    with open(path) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            p = float(r["plan_ns"]) * scale_plan
            fin = float(r["finish_ns"]) * scale_finish
            ip = int(r["is_prog"])
            cf = chase_frac if ip else 0.0
            out.append(Block(
                idx=int(r["idx"]),
                span_bits=int(r["span_bits"]),
                out_len=int(r["out_len"]),
                is_prog=ip,
                pre_edit_ns=p * (1.0 - cf),
                chase_ns=p * cf,
                finish_ns=fin,
                live_bytes=int(r["live_bytes"]),
                cap_bytes=int(r["cap_bytes"]),
                is_full=int(r["out_len"]) >= 65_536,
            ))
    return out


def make_stress(blocks: List[Block], kind: str) -> List[Block]:
    if kind == "as_is":
        return blocks
    if kind == "slow_front_burst":
        srt = sorted(blocks, key=lambda b: b.pre_edit_ns + b.chase_ns, reverse=True)
        slow, rest = srt[:20], srt[20:]
        out, ri, step = [], 0, max(1, len(rest) // len(slow))
        for s in slow:
            out.append(Block(len(out), s.span_bits, s.out_len, s.is_prog, s.pre_edit_ns * 2.5, s.chase_ns * 2.5, s.finish_ns, s.live_bytes, s.cap_bytes, s.is_full))
            for _ in range(step):
                if ri < len(rest):
                    b = rest[ri]; ri += 1
                    out.append(Block(len(out), b.span_bits, b.out_len, b.is_prog, b.pre_edit_ns, b.chase_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full))
        while ri < len(rest):
            b = rest[ri]; ri += 1
            out.append(Block(len(out), b.span_bits, b.out_len, b.is_prog, b.pre_edit_ns, b.chase_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full))
        return out
    if kind == "late_slow_tail":
        srt = sorted(blocks, key=lambda b: b.pre_edit_ns + b.chase_ns)
        return [Block(i, b.span_bits, b.out_len, b.is_prog, b.pre_edit_ns, b.chase_ns, b.finish_ns, b.live_bytes, b.cap_bytes, b.is_full) for i, b in enumerate(srt)]
    raise ValueError(kind)


def sim_early(
    blocks: List[Block],
    workers: int = 10,
    window: int = 40,
    early_len: bool = True,
    inline_front: bool = True,
    producer_sticky: bool = True,
    defer_wait_cap: bool = False,
) -> dict:
    """When early_len=True:
    - Phase 1: pre_edit (runs on Decoder's own scratch, NO Buffer needed yet!)
    - At end of pre_edit, exact out_len is known and published.
    - Advance offset_front through all contiguous blocks with published lengths:
      each block gets an assigned_slot[i] (its exact slice of dst!).
    - If i has ALREADY been assigned dst (i < offset_front):
      run chase + finish IMMEDIATELY on the SAME worker using Decoder's own hot tape!
      ZERO Buffer allocated, ZERO pending queue, ZERO cross-worker handoff!
    - Otherwise (offset not ready yet):
      run chase into a pooled Buffer (popped from free list) and queue into pending_assigned[i]
      (or wait for offset? No — never block a worker!). When offset_front later passes i,
      that Buffer is eligible for Finish by any worker (or its producer if producer_sticky).
    """
    n = len(blocks)
    # Events: (t, seq, wid, kind, idx, buf_id_or_-1)
    ev: List[Tuple[float, int, int, str, int, int]] = []
    seq = 0

    def push(t, wid, kind, idx, bid=-1):
        nonlocal seq
        seq += 1
        heapq.heappush(ev, (t, seq, wid, kind, idx, bid))

    # Buf tracking: bid -> (live, cap, last_w, last_cum)
    next_bid = 0
    global_free: List[int] = []
    worker_free: List[List[int]] = [[] for _ in range(workers)]
    buf_meta = {}
    cum_out = 0
    reuse_sum = 0.0
    reuse_cnt = 0
    f2p_diff = 0
    f2p_tot = 0

    def alloc_buf(wid: int) -> int:
        nonlocal next_bid, f2p_diff, f2p_tot, reuse_sum, reuse_cnt
        bid = -1
        if producer_sticky and worker_free[wid]:
            bid = worker_free[wid].pop()
        elif global_free:
            bid = global_free.pop()
        elif producer_sticky:
            for ow in range(workers):
                if worker_free[ow]:
                    bid = worker_free[ow].pop()
                    break
        if bid >= 0:
            f2p_tot += 1
            if buf_meta[bid][2] != wid:
                f2p_diff += 1
            reuse_sum += cum_out - buf_meta[bid][3]
            reuse_cnt += 1
            return bid
        bid = next_bid
        next_bid += 1
        buf_meta[bid] = [0, 0, wid, cum_out]
        return bid

    def free_buf(wid: int, bid: int):
        buf_meta[bid][2] = wid
        buf_meta[bid][3] = cum_out
        if producer_sticky:
            worker_free[wid].append(bid)
        else:
            global_free.append(bid)

    next_plan = 0
    len_ready = [False] * n
    offset_front = 0  # all 0..offset_front have exact dst slices assigned!
    finish_done_cnt = 0
    pending: List[Optional[Tuple[int, int]]] = [None] * n  # (bid, planner_w) for non-bypassed blocks waiting to Finish
    pending_ready_q: List[int] = []  # indices in pending with idx < offset_front (exact dst slice ready!)
    pending_count = 0
    pending_full = 0
    pending_live = 0
    pending_cap = 0
    pk_pending = 0
    pk_pending_full = 0
    pk_pending_live = 0
    pk_pending_cap = 0

    # Counters
    direct_bypass = 0
    direct_bypass_full = 0
    full_tot = sum(1 for b in blocks if b.is_full)
    p2f_diff = 0
    p2f_full_diff = 0
    p2f_live_MB = 0.0
    p2f_cap_MB = 0.0
    direct_out_bytes = 0
    inline_front_cnt = 0
    busy = [0.0] * workers
    idle_ws: List[int] = []
    last_t = 0.0
    tw_pend_live = 0.0
    tw_pend_cnt = 0.0

    def upd_pk():
        nonlocal pk_pending, pk_pending_full, pk_pending_live, pk_pending_cap
        if pending_count > pk_pending: pk_pending = pending_count
        if pending_full > pk_pending_full: pk_pending_full = pending_full
        if pending_live > pk_pending_live: pk_pending_live = pending_live
        if pending_cap > pk_pending_cap: pk_pending_cap = pending_cap

    def advance_offsets():
        nonlocal offset_front
        while offset_front < n and len_ready[offset_front]:
            if pending[offset_front] is not None:
                heapq.heappush(pending_ready_q, offset_front)
            offset_front += 1

    def take_next(wid: int, t: float) -> bool:
        nonlocal next_plan, pending_count, pending_full, pending_live, pending_cap
        nonlocal p2f_diff, p2f_full_diff, p2f_live_MB, p2f_cap_MB
        # 1. Prefer ready Finish (exact dst slice already assigned!)
        if pending_ready_q:
            idx = heapq.heappop(pending_ready_q)
            bid, pw = pending[idx]  # type: ignore[misc]
            pending[idx] = None
            b = blocks[idx]
            pending_count -= 1
            if b.is_full: pending_full -= 1
            pending_live -= b.live_bytes
            pending_cap -= b.cap_bytes
            if pw != wid:
                p2f_diff += 1
                p2f_live_MB += b.live_bytes / 1e6
                p2f_cap_MB += b.cap_bytes / 1e6
                if b.is_full: p2f_full_diff += 1
            busy[wid] += b.finish_ns
            push(t + b.finish_ns, wid, "fin_done", idx, bid)
            return True
        # 2. Take next Plan inside window relative to offset_front (or oldest unfinished for base)
        ref = offset_front if early_len else finish_done_cnt
        if next_plan < n and next_plan - ref < window:
            idx = next_plan
            next_plan += 1
            b = blocks[idx]
            if early_len:
                busy[wid] += b.pre_edit_ns
                push(t + b.pre_edit_ns, wid, "edit_done", idx, -1)
            else:
                bid = alloc_buf(wid)
                busy[wid] += b.pre_edit_ns + b.chase_ns
                push(t + b.pre_edit_ns + b.chase_ns, wid, "plan_done", idx, bid)
            return True
        return False

    for w in range(workers):
        if not take_next(w, 0.0):
            idle_ws.append(w)

    while ev:
        t, _, wid, kind, idx, bid = heapq.heappop(ev)
        dt = t - last_t
        if dt > 0:
            tw_pend_live += dt * pending_live
            tw_pend_cnt += dt * pending_count
            last_t = t
        b = blocks[idx]

        if kind == "edit_done":
            len_ready[idx] = True
            advance_offsets()
            if idx < offset_front:
                # BYPASS! Exact dst slice already assigned: chase + finish inline on Decoder's own hot tape!
                direct_bypass += 1
                direct_out_bytes += b.out_len
                if b.is_full: direct_bypass_full += 1
                busy[wid] += b.chase_ns + b.finish_ns
                push(t + b.chase_ns + b.finish_ns, wid, "direct_done", idx, -1)
            else:
                # Offset not yet known: chase into a pooled Buffer and queue into pending
                new_bid = alloc_buf(wid)
                busy[wid] += b.chase_ns
                push(t + b.chase_ns, wid, "chase_buf_done", idx, new_bid)
        elif kind == "chase_buf_done":
            buf_meta[bid][0] = b.live_bytes
            buf_meta[bid][1] = max(buf_meta[bid][1], b.cap_bytes)
            buf_meta[bid][2] = wid
            if idx < offset_front and inline_front:
                # Offset became ready while we were chasing! Finish immediately on SAME worker!
                inline_front_cnt += 1
                busy[wid] += b.finish_ns
                push(t + b.finish_ns, wid, "fin_done", idx, bid)
            else:
                pending[idx] = (bid, wid)
                pending_count += 1
                if b.is_full: pending_full += 1
                pending_live += b.live_bytes
                pending_cap += b.cap_bytes
                upd_pk()
                if idx < offset_front:
                    heapq.heappush(pending_ready_q, idx)
                if not take_next(wid, t):
                    idle_ws.append(wid)
        elif kind == "plan_done":
            len_ready[idx] = True
            advance_offsets()
            buf_meta[bid][0] = b.live_bytes
            buf_meta[bid][1] = max(buf_meta[bid][1], b.cap_bytes)
            buf_meta[bid][2] = wid
            if idx < offset_front and inline_front:
                inline_front_cnt += 1
                busy[wid] += b.finish_ns
                push(t + b.finish_ns, wid, "fin_done", idx, bid)
            else:
                pending[idx] = (bid, wid)
                pending_count += 1
                if b.is_full: pending_full += 1
                pending_live += b.live_bytes
                pending_cap += b.cap_bytes
                upd_pk()
                if idx < offset_front:
                    heapq.heappush(pending_ready_q, idx)
                if not take_next(wid, t):
                    idle_ws.append(wid)
        elif kind == "direct_done":
            finish_done_cnt += 1
            cum_out += b.out_len
            if not take_next(wid, t):
                idle_ws.append(wid)
        elif kind == "fin_done":
            finish_done_cnt += 1
            cum_out += b.out_len
            free_buf(wid, bid)
            if not take_next(wid, t):
                idle_ws.append(wid)

        if idle_ws:
            nxt = []
            for ow in idle_ws:
                if not take_next(ow, t):
                    nxt.append(ow)
            idle_ws = nxt

    assert finish_done_cnt == n, f"stuck: {finish_done_cnt}/{n} off={offset_front}"
    ms = last_t / 1e6
    idle_pct = (1.0 - sum(busy) / (workers * last_t)) * 100.0
    return {
        "ms": ms,
        "idle_pct": idle_pct,
        "pkB": next_bid,
        "pkP": pk_pending,
        "pkF": pk_pending_full,
        "pkLvM": pk_pending_live / 1e6,
        "pkCpM": pk_pending_cap / 1e6,
        "meanLvM": (tw_pend_live / last_t / 1e6) if last_t > 0 else 0.0,
        "bypass_pct": 100.0 * direct_bypass / n,
        "bypass_full_pct": 100.0 * direct_bypass_full / max(full_tot, 1),
        "p2f_pct": 100.0 * p2f_diff / n,
        "p2f_full_pct": 100.0 * p2f_full_diff / max(full_tot, 1),
        "p2f_live_MB": p2f_live_MB,
        "p2f_cap_MB": p2f_cap_MB,
        "f2p_pct": 100.0 * f2p_diff / max(f2p_tot, 1),
        "rDstM": (reuse_sum / reuse_cnt / 1e6) if reuse_cnt else 0.0,
        "inl": inline_front_cnt,
    }


def main():
    path = sys.argv[1]
    stress = sys.argv[2] if len(sys.argv) > 2 else "as_is"
    blocks = make_stress(load(path, 0.65, 0.35, 0.25), stress)
    print(f"=== C1 early_len_direct_emit simulation: stress={stress} n={len(blocks)} ===")
    print(f"{'cfg':<22} {'ms':>6} {'idle%':>6} {'pkB':>4} {'pkP':>4} {'pkF':>4} {'pkLvM':>6} {'pkCpM':>6} {'bypF%':>6} {'p2fF%':>6} {'p2fLvM':>6} {'p2fCpM':>6} {'f2p%':>5}")
    for name, kw in [
        ("base_w40", dict(window=40, early_len=False, inline_front=False, producer_sticky=False)),
        ("C2_in_st_w40", dict(window=40, early_len=False, inline_front=True, producer_sticky=True)),
        ("C1_early_w40", dict(window=40, early_len=True, inline_front=True, producer_sticky=True)),
        ("C1_early_w28", dict(window=28, early_len=True, inline_front=True, producer_sticky=True)),
        ("C1_early_w20", dict(window=20, early_len=True, inline_front=True, producer_sticky=True)),
        ("C1_early_w16", dict(window=16, early_len=True, inline_front=True, producer_sticky=True)),
        ("C1_early_w12", dict(window=12, early_len=True, inline_front=True, producer_sticky=True)),
    ]:
        r = sim_early(blocks, **kw)
        print(f"{name:<22} {r['ms']:>6.2f} {r['idle_pct']:>5.2f}% {r['pkB']:>4} {r['pkP']:>4} {r['pkF']:>4} {r['pkLvM']:>6.2f} {r['pkCpM']:>6.2f} {r['bypass_full_pct']:>5.1f}% {r['p2f_full_pct']:>5.1f}% {r['p2f_live_MB']:>6.1f} {r['p2f_cap_MB']:>6.1f} {r['f2p_pct']:>5.1f}")


if __name__ == "__main__":
    main()
