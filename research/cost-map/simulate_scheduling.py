#!/usr/bin/env python3
"""Quantify model-suggested ideas from the 233 Open / 431 total Wikidata blocks:

1. Cost-aware block scheduling (LPT: costliest first within the reorder window W,
   using m known after elimination, or whole-block oracle/proxy) across:
     - 10t_stream (1 scanner + 8 workers, W=40, ordered consumer)
     - 10t_par_fused (10 cores parallel scan + fused spell_settle, W=16..inf)
     - 10t_direct (placed::contiguous Work::Plan + Work::Finish, 10 workers, W=40)
   Evaluated on Wikidata x4 (1,724 blocks, 932 Open), Wikidata 1x (431 blocks, 233 Open),
   and short-stream w00 (37 blocks), with deterministic i9 per-block times (including
   empirical distillate-i9 m3 default-w10 settled_walk times) and +/-15% jitter sensitivity.

2. Per-block strategy choice headroom:
     - Per-block LIMIT and (LIMIT, INLINE) oracle (from param-sweep-summary.json)
     - Per-block Open vs Segmented routing headroom on the 233 Open blocks
     - Per-block chase/spelling heterogeneity (L2 vs L3 working set, long_spells fraction)

Writes: research/cost-map/results/scheduling-and-strategy.json
"""
from __future__ import annotations

import csv
import heapq
import io
import json
import math
import random
import subprocess
import tarfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
RES = HERE / "results"
ROOT = HERE.parents[1]


def load_block_times_i9() -> list[dict[str, Any]]:
    """Build calibrated per-block i9 10T stage timings (ms) for all 431 Wikidata blocks."""
    prices = json.loads((RES / "i9-prices.json").read_text())
    s10s = prices["stage_counters_i9"]["default"]["10t_stream"]["stages"]
    s10d = prices["stage_counters_i9"]["default"]["10t_direct"]["stages"]
    c4 = prices["counts_x4"]

    # Empirical i9 10T settled_walk times from distillate-i9 m3 default-w10 (233 Open blocks, ms)
    raw = subprocess.check_output(
        ["git", "show", "origin/evidence:distillate-i9/run-20261218T105848Z.tar.gz"],
        cwd=ROOT,
    )
    m3_w10_min_ms: dict[int, float] = {}
    m3_w10_med_ms: dict[int, float] = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        text = tf.extractfile("run-20261218T105848Z/m3/default-w10.tsv").read().decode()
        for ln in text.splitlines()[1:]:
            if not ln.strip():
                continue
            parts = ln.split("\t")
            b = int(parts[0])
            ns = sorted(int(x) for x in parts[2:])
            m3_w10_min_ms[b] = ns[0] / 1e6
            m3_w10_med_ms[b] = ns[len(ns) // 2] / 1e6

    # Stage prices (ms per unit on 10T)
    p_magic = s10d["magic_scan"]["ns_per_unit"]["median"] / 1e6
    p_huff_s = s10s["huffman_scan"]["ns_per_unit"]["median"] / 1e6
    p_huff_d = s10d["huffman_scan"]["ns_per_unit"]["median"] / 1e6
    p_mtf = s10s["mtf_rle2"]["ns_per_unit"]["median"] / 1e6
    p_pass1 = s10s["pass1"]["ns_per_unit"]["median"] / 1e6
    p_ind = s10s["induction"]["ns_per_unit"]["median"] / 1e6
    p_wir = s10s["wiring"]["ns_per_unit"]["median"] / 1e6
    p_chs = s10s["chase_or_walk"]["ns_per_unit"]["median"] / 1e6
    p_sp_dir = s10d["spelling"]["ns_per_unit"]["median"] / 1e6
    p_rle_dir = s10d["rle1"]["ns_per_unit"]["median"] / 1e6
    p_crc_dir = s10d["crc"]["ns_per_unit"]["median"] / 1e6
    p_fb = s10s["fallback_bwt"]["ms_x4"]["median"] / (4.0 * 198.0)  # ~0.0011 ms per runt block

    # Scale m3 default-w10 min (94.19 ms x1 -> 376.8 ms x4) to match 10t_stream chase+spell_settle (380.5 ms x4)
    m3_scale = (s10s["chase_or_walk"]["ms_x4"]["median"] + s10s["spell_settle"]["ms_x4"]["median"]) / (
        4.0 * sum(m3_w10_min_ms.values())
    )

    blocks = []
    with (RES / "block-costs.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            b = int(r["block"])
            is_open = r["is_open"] == "1"
            n = float(r["n"])
            out_b = float(r["out_bytes"])
            hs = float(r["huff_syms"])
            mr = float(r["mtf_runs"])
            m = float(r["m"])
            steps = float(r["steps"])
            bands = float(r["bands"])
            ls = float(r["long_spells"])

            t_magic = out_b * p_magic
            t_scan_s = hs * p_huff_s
            t_scan_d = hs * p_huff_d
            t_mtf = mr * p_mtf
            if is_open:
                t_p1 = mr * p_pass1
                t_ind = steps * p_ind
                t_wir = (0.36 * m + 0.64 * bands * (c4["m"] / c4["bands"])) * p_wir
                # Use empirical i9 m3 default-w10 settled_walk time (scaled by 1.010 to match stage-counters-i9)!
                t_sw = m3_w10_min_ms[b] * m3_scale
                t_chs = m * p_chs
                t_finish_dir = m * p_sp_dir + out_b * (p_rle_dir + p_crc_dir)
                t_plan_dir = t_magic + t_scan_d + t_mtf + t_p1 + t_ind + t_wir + t_chs
            else:
                t_p1 = 0.0
                t_ind = 0.0
                t_wir = 0.0
                t_sw = p_fb
                t_chs = 0.0
                t_finish_dir = p_fb * 0.5
                t_plan_dir = t_magic + t_scan_d + t_mtf + p_fb * 0.5

            # Phase 1 (before m is known / through elimination) vs Phase 2 (after elimination, driven by m!)
            t_pre_elim_pf = t_magic + t_scan_d + t_mtf + t_p1 + t_ind
            t_post_elim = t_wir + t_sw
            t_worker_stream = t_mtf + t_p1 + t_ind + t_wir + t_sw
            t_whole_pf = t_pre_elim_pf + t_post_elim

            blocks.append({
                "block": b,
                "is_open": is_open,
                "n": n,
                "m": m,
                "huff_syms": hs,
                "long_spells": ls,
                "t_scan_s": t_scan_s,
                "t_worker_stream": t_worker_stream,
                "t_pre_elim_pf": t_pre_elim_pf,
                "t_post_elim": t_post_elim,
                "t_whole_pf": t_whole_pf,
                "t_plan_dir": t_plan_dir,
                "t_finish_dir": t_finish_dir,
            })
    return blocks


def sim_10t_stream(
    blocks: list[dict[str, Any]],
    n_workers: int,
    window: int,
    policy: str,  # "fifo", "lpt_whole", "lpt_m_twophase"
) -> dict[str, float]:
    """Discrete-event simulator of BzReader::parallel (1 scanner + N workers + ordered reader)."""
    N = len(blocks)
    # State
    next_scan = 0
    front = 0
    done = [False] * N
    # Ready queues:
    # For single-phase: ready_w holds block indices waiting for a worker
    # For two-phase: ready_p1 (mtf+p1+ind), ready_p2 (wir+sw, prioritized by m!)
    ready_p1: list[int] = []
    ready_p2: list[int] = []
    worker_free = [True] * n_workers
    scanner_busy = False
    t_scan_done = 0.0
    ev: list[tuple[float, int, str, int]] = []  # (time, seq, kind, payload)
    seq = 0

    def push_ev(t: float, kind: str, payload: int) -> None:
        nonlocal seq
        seq += 1
        heapq.heappush(ev, (t, seq, kind, payload))

    def try_dispatch(now: float) -> None:
        nonlocal next_scan, scanner_busy
        # Start scanner if idle and window has space
        if not scanner_busy and next_scan < N and (next_scan - front) < window:
            scanner_busy = True
            b = next_scan
            next_scan += 1
            push_ev(now + blocks[b]["t_scan_s"], "scan_done", b)
        # Dispatch idle workers
        for w in range(n_workers):
            if not worker_free[w]:
                continue
            if policy == "lpt_m_twophase":
                # Prefer Phase 2 (finishes front / drains window), ordered by largest m (or front priority)
                if ready_p2:
                    # Pick block with largest m (costliest post-elim first!)
                    idx = max(range(len(ready_p2)), key=lambda i: blocks[ready_p2[i]]["m"])
                    b = ready_p2.pop(idx)
                    worker_free[w] = False
                    push_ev(now + blocks[b]["t_post_elim"], "p2_done", (w << 20) | b)
                elif ready_p1:
                    b = ready_p1.pop(0)
                    worker_free[w] = False
                    t_p1_only = blocks[b]["t_worker_stream"] - blocks[b]["t_post_elim"]
                    push_ev(now + t_p1_only, "p1_done", (w << 20) | b)
            else:
                if ready_p1:
                    if policy == "lpt_whole":
                        idx = max(range(len(ready_p1)), key=lambda i: blocks[ready_p1[i]]["t_worker_stream"])
                        b = ready_p1.pop(idx)
                    else:
                        b = ready_p1.pop(0)
                    worker_free[w] = False
                    push_ev(now + blocks[b]["t_worker_stream"], "w_done", (w << 20) | b)

    now = 0.0
    try_dispatch(0.0)
    while ev:
        now, _, kind, payload = heapq.heappop(ev)
        if kind == "scan_done":
            scanner_busy = False
            t_scan_done = now
            ready_p1.append(payload)
        elif kind == "p1_done":
            w = payload >> 20
            b = payload & ((1 << 20) - 1)
            worker_free[w] = True
            ready_p2.append(b)
        elif kind in ("w_done", "p2_done"):
            w = payload >> 20
            b = payload & ((1 << 20) - 1)
            worker_free[w] = True
            done[b] = True
            while front < N and done[front]:
                front += 1
        try_dispatch(now)

    assert front == N
    tot_w = sum(b["t_worker_stream"] for b in blocks)
    return {
        "makespan_ms": now,
        "scanner_done_ms": t_scan_done,
        "tail_after_scanner_ms": now - t_scan_done,
        "ideal_worker_ms": tot_w / n_workers,
    }


def sim_10t_parallel(
    blocks: list[dict[str, Any]],
    n_cores: int,
    window: int,
    policy: str,  # "fifo", "lpt_whole", "lpt_m_twophase", "lpt_m_twophase_frontfirst", "lpt_whole_unbounded"
    ordered_window: bool = True,
) -> dict[str, float]:
    """Discrete-event simulator of 10-core parallel-scan + fused-settle pool."""
    N = len(blocks)
    if policy == "lpt_whole_unbounded":
        # Classic Graham LPT across all N blocks, zero window constraint
        order = sorted(range(N), key=lambda i: -blocks[i]["t_whole_pf"])
        cores = [0.0] * n_cores
        for b in order:
            c = min(range(n_cores), key=lambda j: cores[j])
            cores[c] += blocks[b]["t_whole_pf"]
        tot = sum(b["t_whole_pf"] for b in blocks)
        return {
            "makespan_ms": max(cores),
            "ideal_ms": tot / n_cores,
            "tail_ms": max(cores) - tot / n_cores,
            "core_min_ms": min(cores),
        }

    # Pool with reorder window W: blocks in [front, min(N, front + W)) are eligible
    front = 0
    done = [False] * N
    # For single-phase: started[b] tracks whether block b has started
    started = [False] * N
    # For two-phase: p1_started[b], p2_ready list
    p2_ready: list[int] = []
    worker_free = [True] * n_cores
    core_busy = [0.0] * n_cores
    ev: list[tuple[float, int, str, int]] = []
    seq = 0

    def push_ev(t: float, kind: str, payload: int) -> None:
        nonlocal seq
        seq += 1
        heapq.heappush(ev, (t, seq, kind, payload))

    def try_dispatch(now: float) -> None:
        hi = min(N, front + window) if ordered_window else N
        for w in range(n_cores):
            if not worker_free[w]:
                continue
            if policy in ("lpt_m_twophase", "lpt_m_twophase_frontfirst"):
                # Phase 2 has exact m known after elimination!
                if p2_ready:
                    if policy == "lpt_m_twophase_frontfirst" and front in p2_ready:
                        p2_ready.remove(front)
                        b = front
                    else:
                        idx = max(range(len(p2_ready)), key=lambda i: blocks[p2_ready[i]]["m"])
                        b = p2_ready.pop(idx)
                    worker_free[w] = False
                    dt = blocks[b]["t_post_elim"]
                    core_busy[w] += dt
                    push_ev(now + dt, "p2_done", (w << 20) | b)
                    continue
                # Else pick next unstarted Phase 1 within window
                cand = [i for i in range(front, hi) if not started[i]]
                if cand:
                    b = cand[0]  # FIFO Phase 1 (before m is known)
                    started[b] = True
                    worker_free[w] = False
                    dt = blocks[b]["t_pre_elim_pf"]
                    core_busy[w] += dt
                    push_ev(now + dt, "p1_done", (w << 20) | b)
            else:
                cand = [i for i in range(front, hi) if not started[i]]
                if not cand:
                    continue
                if policy == "lpt_whole":
                    b = max(cand, key=lambda i: blocks[i]["t_whole_pf"])
                elif policy == "lpt_huff_proxy":
                    # Pre-elimination observable proxy: huff_syms (known from compressed size / scan)
                    b = max(cand, key=lambda i: blocks[i]["huff_syms"])
                else:
                    b = cand[0]
                started[b] = True
                worker_free[w] = False
                dt = blocks[b]["t_whole_pf"]
                core_busy[w] += dt
                push_ev(now + dt, "done", (w << 20) | b)

    now = 0.0
    try_dispatch(0.0)
    while ev:
        now, _, kind, payload = heapq.heappop(ev)
        w = payload >> 20
        b = payload & ((1 << 20) - 1)
        worker_free[w] = True
        if kind == "p1_done":
            p2_ready.append(b)
        else:
            done[b] = True
            while front < N and done[front]:
                front += 1
        try_dispatch(now)

    assert front == N
    tot = sum(b["t_whole_pf"] for b in blocks)
    return {
        "makespan_ms": now,
        "ideal_ms": tot / n_cores,
        "tail_ms": now - tot / n_cores,
        "core_min_ms": min(core_busy),
    }


def sim_10t_direct_contiguous(
    blocks: list[dict[str, Any]],
    n_cores: int,
    window: int,
    policy: str,  # "fifo", "lpt_finish_m"
) -> dict[str, float]:
    """Exact simulator of src/placed/contiguous.rs Pool::take() (Work::Plan + Work::Finish).

    Note: in placed::contiguous, Work::Finish for block i can only start once st.front reaches i
    (because dst slice offsets are determined sequentially by plan.len of 0..i-1). Once st.front
    advances past i, Finish(i) is completely independent and can run in ANY order!
    In FIFO mode, Finish(front) is immediately handed to the first free worker; in LPT mode,
    when multiple Finish jobs become unlocked simultaneously (e.g. a burst of planned blocks
    behind a slow front block), they are dispatched costliest-m first!
    """
    N = len(blocks)
    next_plan = 0
    front = 0
    planned = [False] * N
    finish_ready: list[int] = []
    worker_free = [True] * n_cores
    finished_cnt = 0
    ev: list[tuple[float, int, str, int]] = []
    seq = 0

    def push_ev(t: float, kind: str, payload: int) -> None:
        nonlocal seq
        seq += 1
        heapq.heappush(ev, (t, seq, kind, payload))

    def advance_front() -> None:
        nonlocal front
        while front < N and planned[front]:
            finish_ready.append(front)
            front += 1

    def try_dispatch(now: float) -> None:
        nonlocal next_plan
        advance_front()
        for w in range(n_cores):
            if not worker_free[w]:
                continue
            if finish_ready:
                if policy == "lpt_finish_m":
                    idx = max(range(len(finish_ready)), key=lambda i: blocks[finish_ready[i]]["m"])
                    b = finish_ready.pop(idx)
                else:
                    b = finish_ready.pop(0)
                worker_free[w] = False
                push_ev(now + blocks[b]["t_finish_dir"], "finish_done", (w << 20) | b)
            elif next_plan < N and (next_plan - front) < window:
                b = next_plan
                next_plan += 1
                worker_free[w] = False
                push_ev(now + blocks[b]["t_plan_dir"], "plan_done", (w << 20) | b)

    now = 0.0
    try_dispatch(0.0)
    while ev:
        now, _, kind, payload = heapq.heappop(ev)
        w = payload >> 20
        b = payload & ((1 << 20) - 1)
        worker_free[w] = True
        if kind == "plan_done":
            planned[b] = True
        else:
            finished_cnt += 1
        try_dispatch(now)

    assert finished_cnt == N
    tot = sum(b["t_plan_dir"] + b["t_finish_dir"] for b in blocks)
    return {
        "makespan_ms": now,
        "ideal_ms": tot / n_cores,
        "tail_ms": now - tot / n_cores,
    }


def main() -> None:
    blocks_x1 = load_block_times_i9()
    blocks_x4 = []
    for _rep in range(4):
        for b in blocks_x1:
            blocks_x4.append(dict(b))
    blocks_w00 = blocks_x1[:37]

    open_x1 = [b for b in blocks_x1 if b["is_open"]]
    open_times = sorted(b["t_whole_pf"] for b in open_x1)
    mean_o = sum(open_times) / len(open_times)
    sd_o = math.sqrt(sum((x - mean_o) ** 2 for x in open_times) / len(open_times))
    print("=== PER-BLOCK i9 10T PAR+FUSED COST DISTRIBUTION (233 Open blocks, 198 runts) ===")
    print(
        f"  Open (n=233): min={open_times[0]:.3f}ms med={open_times[len(open_times)//2]:.3f}ms "
        f"mean={mean_o:.3f}ms p90={open_times[int(0.9*len(open_times))]:.3f}ms "
        f"max={open_times[-1]:.3f}ms (max/mean={open_times[-1]/mean_o:.2f}x, CV={sd_o/mean_o:.3f})"
    )
    print(f"  Last 15 blocks of Wikidata (ms): {[round(b['t_whole_pf'], 2) for b in blocks_x1[-15:]]}")
    print(f"  Last 15 Open blocks m (k):       {[round(b['m']/1e3, 1) for b in open_x1[-15:]]}")

    results: dict[str, Any] = {
        "block_cost_stats": {
            "open_count": len(open_x1),
            "runt_count": len(blocks_x1) - len(open_x1),
            "open_min_ms": round(open_times[0], 4),
            "open_med_ms": round(open_times[len(open_times) // 2], 4),
            "open_mean_ms": round(mean_o, 4),
            "open_p90_ms": round(open_times[int(0.9 * len(open_times))], 4),
            "open_max_ms": round(open_times[-1], 4),
            "open_cv": round(sd_o / mean_o, 4),
        },
        "simulations": {},
    }

    # 1. 10t_stream (1 scanner + 8 workers, W=40)
    print("\n=== 1. 10t_stream (1 scanner + 8 workers, W=40) ===")
    s_stream = {}
    for corpus_name, blks in [("wikidata_x4", blocks_x4), ("wikidata_x1", blocks_x1)]:
        s_stream[corpus_name] = {}
        base = sim_10t_stream(blks, 8, 40, "fifo")
        for pol in ("fifo", "lpt_whole", "lpt_m_twophase"):
            r = sim_10t_stream(blks, 8, 40, pol)
            gain_pct = 100.0 * (base["makespan_ms"] - r["makespan_ms"]) / base["makespan_ms"]
            s_stream[corpus_name][pol] = {**r, "gain_pct_vs_fifo": round(gain_pct, 3)}
            print(
                f"  {corpus_name:12s} {pol:16s}: makespan={r['makespan_ms']:7.3f}ms "
                f"(scan={r['scanner_done_ms']:7.3f}, tail={r['tail_after_scanner_ms']:5.3f}) gain={gain_pct:+.3f}%"
            )
    results["simulations"]["10t_stream"] = s_stream

    # 2. 10t_par_fused (10 cores parallel scan + fused settle)
    print("\n=== 2. 10t_par_fused (10 cores, no single-scanner bottleneck) ===")
    s_par = {}
    for corpus_name, blks in [("wikidata_x4", blocks_x4), ("wikidata_x1", blocks_x1), ("w00_37blk", blocks_w00)]:
        s_par[corpus_name] = {}
        base_40 = sim_10t_parallel(blks, 10, 40, "fifo", ordered_window=True)
        for W in (16, 40, 80, 10000):
            w_lbl = "inf" if W >= 10000 else str(W)
            for pol in ("fifo", "lpt_m_twophase", "lpt_m_twophase_frontfirst", "lpt_whole", "lpt_huff_proxy"):
                if W >= 10000 and pol not in ("fifo", "lpt_whole", "lpt_m_twophase"):
                    continue
                r = sim_10t_parallel(blks, 10, W, pol, ordered_window=(W < 10000))
                gain_pct = 100.0 * (base_40["makespan_ms"] - r["makespan_ms"]) / base_40["makespan_ms"]
                s_par[corpus_name][f"W{w_lbl}_{pol}"] = {**r, "gain_pct_vs_W40_fifo": round(gain_pct, 3)}
                if W in (40, 10000):
                    print(
                        f"  {corpus_name:12s} W={w_lbl:3s} {pol:26s}: makespan={r['makespan_ms']:7.3f}ms "
                        f"(ideal={r['ideal_ms']:7.3f}, tail={r['tail_ms']:5.3f}) gain={gain_pct:+.3f}%"
                    )
        # Also global unbounded LPT ceiling
        r_unb = sim_10t_parallel(blks, 10, 10000, "lpt_whole_unbounded", ordered_window=False)
        gain_unb = 100.0 * (base_40["makespan_ms"] - r_unb["makespan_ms"]) / base_40["makespan_ms"]
        s_par[corpus_name]["global_lpt_ceiling"] = {**r_unb, "gain_pct_vs_W40_fifo": round(gain_unb, 3)}
        print(
            f"  {corpus_name:12s} {'GLOBAL LPT CEILING':32s}: makespan={r_unb['makespan_ms']:7.3f}ms "
            f"(ideal={r_unb['ideal_ms']:7.3f}, tail={r_unb['tail_ms']:5.3f}) gain={gain_unb:+.3f}%"
        )
    results["simulations"]["10t_par_fused"] = s_par

    # 3. 10t_direct (placed::contiguous Work::Plan + Work::Finish, 10 cores, W=40)
    print("\n=== 3. 10t_direct (placed::contiguous Work::Plan + Work::Finish, 10 cores, W=40) ===")
    s_dir = {}
    for corpus_name, blks in [("wikidata_x4", blocks_x4), ("wikidata_x1", blocks_x1)]:
        base = sim_10t_direct_contiguous(blks, 10, 40, "fifo")
        lpt = sim_10t_direct_contiguous(blks, 10, 40, "lpt_finish_m")
        g = 100.0 * (base["makespan_ms"] - lpt["makespan_ms"]) / base["makespan_ms"]
        s_dir[corpus_name] = {"fifo": base, "lpt_finish_m": {**lpt, "gain_pct_vs_fifo": round(g, 3)}}
        print(
            f"  {corpus_name:12s} fifo={base['makespan_ms']:7.3f}ms (tail={base['tail_ms']:5.3f}) | "
            f"lpt_finish_m={lpt['makespan_ms']:7.3f}ms (tail={lpt['tail_ms']:5.3f}) gain={g:+.3f}%"
        )
    results["simulations"]["10t_direct_contiguous"] = s_dir

    # 4. Monte Carlo +/-15% hardware jitter sensitivity (200 trials on Wikidata x4 & x1, W=40, 10t_par_fused)
    print("\n=== 4. Monte Carlo +/-15% per-block jitter sensitivity (200 trials, 10t_par_fused W=40) ===")
    mc_out = {}
    rng = random.Random(20261219)
    for corpus_name, blks in [("wikidata_x4", blocks_x4), ("wikidata_x1", blocks_x1)]:
        gains_2p = []
        gains_wh = []
        tails_fifo = []
        for _ in range(200):
            jblks = []
            for b in blks:
                f1 = math.exp(rng.gauss(0.0, 0.15))
                f2 = math.exp(rng.gauss(0.0, 0.15))
                jb = dict(b)
                jb["t_pre_elim_pf"] = b["t_pre_elim_pf"] * f1
                jb["t_post_elim"] = b["t_post_elim"] * f2
                jb["t_whole_pf"] = jb["t_pre_elim_pf"] + jb["t_post_elim"]
                jblks.append(jb)
            rf = sim_10t_parallel(jblks, 10, 40, "fifo", ordered_window=True)
            r2 = sim_10t_parallel(jblks, 10, 40, "lpt_m_twophase_frontfirst", ordered_window=True)
            rw = sim_10t_parallel(jblks, 10, 40, "lpt_whole", ordered_window=True)
            tails_fifo.append(100.0 * rf["tail_ms"] / rf["makespan_ms"])
            gains_2p.append(100.0 * (rf["makespan_ms"] - r2["makespan_ms"]) / rf["makespan_ms"])
            gains_wh.append(100.0 * (rf["makespan_ms"] - rw["makespan_ms"]) / rf["makespan_ms"])
        gains_2p.sort()
        gains_wh.sort()
        tails_fifo.sort()
        mc_out[corpus_name] = {
            "fifo_tail_pct_med": round(tails_fifo[100], 3),
            "fifo_tail_pct_p95": round(tails_fifo[190], 3),
            "twophase_lpt_gain_pct_med": round(gains_2p[100], 3),
            "twophase_lpt_gain_pct_p95": round(gains_2p[190], 3),
            "whole_lpt_gain_pct_med": round(gains_wh[100], 3),
            "whole_lpt_gain_pct_p95": round(gains_wh[190], 3),
        }
        print(
            f"  {corpus_name:12s}: FIFO tail med={tails_fifo[100]:.2f}% (p95={tails_fifo[190]:.2f}%) | "
            f"2-phase LPT(m) gain med={gains_2p[100]:+.2f}% (p95={gains_2p[190]:+.2f}%) | "
            f"whole LPT gain med={gains_wh[100]:+.2f}% (p95={gains_wh[190]:+.2f}%)"
        )
    results["simulations"]["monte_carlo_jitter"] = mc_out

    # 5. Per-block strategy choice heterogeneity on 233 Open blocks
    m_over_n = [b["m"] / b["n"] for b in open_x1]
    ls_frac = [b["long_spells"] / b["m"] for b in open_x1]
    l2_fit = sum(1 for b in open_x1 if 4.0 * b["m"] <= 256 * 1024)
    dense_gt20 = sum(1 for x in m_over_n if x >= 0.20)
    dense_gt25 = sum(1 for x in m_over_n if x >= 0.25)
    strat = {
        "m_over_n_min": round(min(m_over_n), 4),
        "m_over_n_med": round(sorted(m_over_n)[len(m_over_n) // 2], 4),
        "m_over_n_max": round(max(m_over_n), 4),
        "blocks_m_over_n_ge_020": dense_gt20,
        "blocks_m_over_n_ge_025": dense_gt25,
        "blocks_links_fit_256k_l2": l2_fit,
        "blocks_links_exceed_256k_l2": len(open_x1) - l2_fit,
        "long_spells_frac_min": round(min(ls_frac), 4),
        "long_spells_frac_med": round(sorted(ls_frac)[len(ls_frac) // 2], 4),
        "long_spells_frac_max": round(max(ls_frac), 4),
    }
    ps_path = RES / "param-sweep-summary.json"
    if ps_path.exists():
        strat["param_sweep_oracle"] = json.loads(ps_path.read_text())["per_block_oracle"]
    results["per_block_strategy"] = strat
    print("\n=== 5. PER-BLOCK STRATEGY CHOICE HETEROGENEITY (233 Open blocks) ===")
    print(json.dumps(strat, indent=2))

    (RES / "scheduling-and-strategy.json").write_text(json.dumps(results, indent=2) + "\n")
    print("\nSaved research/cost-map/results/scheduling-and-strategy.json")


if __name__ == "__main__":
    main()
