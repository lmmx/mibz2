#!/usr/bin/env python3
"""Event-driven per-core-pair SMT contention & HoL-dispatch replay for 14-20T decode_parallel.

Anchored in:
- Fresh v0.5.38 i9-10900K counters (origin/evidence 042915f95, bench-ten-worker-memory-traffic-i9):
  default base x4 10T = 127.09 ms wall, 961.16 user + 255.64 sys = 1216.80 core-ms,
  219,041 minor faults, 3.254 GB IMC DRAM (1.414R + 1.840W), 5,996.6 M cycles (4.897 GHz).
- Clean min-of-4-copies block distributions from wd-x4-blocks.csv (1,724 blocks, 932 Open).

Models:
- Dynamic instantaneous per-core SMT overlap (a thread pays alpha_PF / alpha_FP / alpha_FF
  ONLY while its physical-core sibling is actively executing; parked siblings cost alpha=1.0).
- Explicit kernel fault scaling (f_sys share of Finish scales with concurrent faulting helpers).
- Explicit priced overheads: cross-core Program+tape transfer, L3 window-buffer pressure,
  per-block Mutex/Condvar handoff, thread spawn/join scaling beyond 10T, and fixed serial tail.
- Optional OpenCells 8->9 cliff relief for P=8 / P=9 dedicated-Finish-core topologies.
"""
from __future__ import annotations

import csv
import heapq
import json
import math
import pathlib
import statistics as st
import sys
from dataclasses import dataclass

ROOT = pathlib.Path(__file__).resolve().parent
CSV_PATH = ROOT / "results" / "wd-x4-blocks.csv"
OUT_JSON = ROOT / "results" / "replay-results.json"

# v0.5.38 i9-10900K anchor (bench-ten-worker-memory-traffic-i9, 2026-12-26T19:12Z)
I9_BASE_WALL_MS = 127.09
I9_BASE_USER_MS = 961.16
I9_BASE_SYS_MS = 255.64
I9_BASE_CORE_MS = I9_BASE_USER_MS + I9_BASE_SYS_MS  # 1216.80
I9_SERIAL_TAIL_10T_MS = 4.85  # RECONCILIATION.md fixed serial/spawn/valid/drop residual
I9_POOL_CORE_MS = 1205.0      # core-ms inside worker pool (~12 core-ms in candidates/valid/drop)

# Scenario totals (Plan + Finish = 1205.0 core-ms on x4, keeping total compute constant)
SCENARIOS = {
    "A_fin_heavy": {"plan_ms": 695.0, "fin_ms": 510.0, "f_sys": 240.0 / 510.0, "desc": "58:42 (v0.5.33 minus ~100ms front-ranks)"},
    "B_balanced":  {"plan_ms": 785.0, "fin_ms": 420.0, "f_sys": 240.0 / 420.0, "desc": "65:35 (balanced post-0.5.38 estimate)"},
    "C_plan_heavy":{"plan_ms": 965.0, "fin_ms": 240.0, "f_sys": 140.0 / 240.0, "desc": "80:20 (VM ratio shape; Plan-dominated)"},
    "G_text_guard":{"plan_ms": 1085.0, "fin_ms": 120.0, "f_sys": 57.0 / 120.0, "desc": "90:10 (text/random Plan-dominated guard)"},
}


def load_blocks(plan_target_ms: float, fin_target_ms: float):
    rows = list(csv.DictReader(open(CSV_PATH)))
    n1 = len(rows) // 4
    clean_p, clean_f, in_b, buf_b, is_prog = [], [], [], [], []
    for copy in range(4):
        for b in range(n1):
            pv = min(int(rows[k * n1 + b]["plan_ns"]) for k in range(4))
            fv = min(int(rows[k * n1 + b]["finish_fresh_ns"]) for k in range(4))
            r = rows[copy * n1 + b]
            clean_p.append(pv)
            clean_f.append(fv)
            in_b.append(int(r["in_bytes"]))
            buf_b.append(int(r["prog_heap_bytes"]) + int(r["tape_bytes"]))
            is_prog.append(r["is_program"] == "1")
    sp = sum(clean_p)
    sf = sum(clean_f)
    # Rescale to target scenario core-ms (units: milliseconds)
    plan = [x * (plan_target_ms / sp) for x in clean_p]
    fin = [x * (fin_target_ms / sf) for x in clean_f]
    return plan, fin, in_b, buf_b, is_prog


@dataclass(frozen=True)
class Topology:
    name: str
    # Each entry is (role_list) for one physical core (length 1 or 2)
    # Role: 'H' (homo Plan+Finish), 'P' (Plan only), 'F' (Finish only)
    cores: tuple[tuple[str, ...], ...]
    cliff_relief_ms: float = 0.0  # OpenCells L3 relief subtracted from Plan total when P<10

    @property
    def n_threads(self) -> int:
        return sum(len(c) for c in self.cores)

    @property
    def n_plan(self) -> int:
        return sum(1 for c in self.cores for r in c if r in ("P", "H"))

    @property
    def n_fin(self) -> int:
        return sum(1 for c in self.cores for r in c if r in ("F", "H"))


def make_topologies(cliff8: float = 0.0, cliff9: float = 0.0) -> list[Topology]:
    def topo_10p_f(f: int) -> Topology:
        cores = tuple([("P", "F")] * f + [("P",)] * (10 - f))
        return Topology(f"10P+{f}F_smt", cores, 0.0)

    return [
        Topology("base_10H", tuple([("H",)] * 10), 0.0),
        topo_10p_f(4),   # 14T: 6 solo P + 4 (P,F)
        topo_10p_f(6),   # 16T: 4 solo P + 6 (P,F)
        topo_10p_f(8),   # 18T: 2 solo P + 8 (P,F)
        topo_10p_f(10),  # 20T: 0 solo P + 10 (P,F)
        # Dedicated-Finish-core topologies (ZERO Plan SMT interference!)
        Topology("9P_solo+1F_solo", tuple([("P",)] * 9 + [("F",)]), cliff9),
        Topology("9P_solo+2F_FF", tuple([("P",)] * 9 + [("F", "F")]), cliff9),
        Topology("9P_solo+1F_solo+4F_smt", tuple([("P", "F")] * 4 + [("P",)] * 5 + [("F",)]), cliff9),
        Topology("8P_solo+2F_solo", tuple([("P",)] * 8 + [("F",)] * 2), cliff8),
        Topology("8P_solo+4F_2FF", tuple([("P",)] * 8 + [("F", "F")] * 2), cliff8),
        Topology("8P_solo+4F_2FF+2F_smt", tuple([("P", "F")] * 2 + [("P",)] * 6 + [("F", "F")] * 2), cliff8),
        Topology("8P_solo+4F_2FF+4F_smt", tuple([("P", "F")] * 4 + [("P",)] * 4 + [("F", "F")] * 2), cliff8),
        Topology("8P_solo+4F_2FF+6F_smt", tuple([("P", "F")] * 6 + [("P",)] * 2 + [("F", "F")] * 2), cliff8),
    ]


def simulate(
    topo: Topology,
    plan_ms: list[float],
    fin_ms: list[float],
    in_b: list[int],
    buf_b: list[int],
    *,
    policy: str = "fifo",        # fifo | solo_first | solo_first_lpt
    window: int = 40,
    gap: int = 2,                # min index gap ahead of front for SMT-shared P when solo P exists
    lookahead: int = 12,         # LPT lookahead window for compressed-size ordering
    alpha_pf: float = 1.25,      # Plan slowdown when sharing core with active Finish
    alpha_fp: float = 1.25,      # Finish slowdown when sharing core with active Plan
    alpha_ff: float = 1.35,      # Finish slowdown when sharing core with active Finish
    f_sys: float = 0.47,         # fraction of Finish work that is kernel faults/zeroing
    gamma_k: float = 0.015,      # per-extra-active-Finish kernel fault contention slope
    xfer_ns_per_kib: float = 5.0,# cross-core Program+tape transfer cost (ns/KiB)
    sync_us_split: float = 2.0,  # Mutex+Condvar per handoff in split mode (us)
    sync_us_base: float = 0.8,   # Mutex+Condvar per block in homo mode (us)
    spawn_ms_per_extra: float = 0.08, # wall ms per thread beyond 10
    l3_win_tax_per_10buf: float = 0.005, # fractional Plan tax per 10 buffers above 20
    finish_first_homo: bool = True,
    serial_tail_ms: float = I9_SERIAL_TAIL_10T_MS,
) -> dict:
    """Continuous-time event-driven replay with exact dynamic core-pair SMT rates."""
    n_blocks = len(plan_ms)
    # Apply OpenCells relief uniformly to Plan if P < 10
    p_scale = max(0.5, (sum(plan_ms) - topo.cliff_relief_ms) / sum(plan_ms))
    if p_scale != 1.0:
        plan_ms = [x * p_scale for x in plan_ms]

    # Extra L3 pressure from extra in-flight buffers beyond base 10W (window=40 -> 20 extra)
    if topo.name != "base_10H":
        extra_bufs = max(0, (window + topo.n_fin) - 20)
        l3_mult = 1.0 + l3_win_tax_per_10buf * (extra_bufs / 10.0)
        if l3_mult != 1.0:
            plan_ms = [x * l3_mult for x in plan_ms]

    # Build thread list
    threads = []
    for cid, roles in enumerate(topo.cores):
        shared_with_f = ("F" in roles) and (len(roles) == 2)
        for slot, role in enumerate(roles):
            threads.append({
                "id": len(threads),
                "core": cid,
                "role": role,
                "is_shared_core": len(roles) == 2,
                "is_smt_plan": (role == "P" and shared_with_f),
                "state": "idle",       # idle | plan | finish
                "rem": 0.0,            # remaining solo-equivalent ms
                "blk": -1,
                "producer_core": -1,
                "busy_ms": 0.0,
                "plan_busy_ms": 0.0,
                "fin_busy_ms": 0.0,
                "idle_ms": 0.0,
                "overlap_ms": 0.0,
                "sync_rem": 0.0,
            })

    core_threads: list[list[int]] = [[] for _ in topo.cores]
    for th in threads:
        core_threads[th["core"]].append(th["id"])

    n_solo_p = sum(1 for th in threads if th["role"] == "P" and not th["is_smt_plan"])
    has_solo_p = n_solo_p > 0

    # Block state: 0=unassigned, 1=planning, 2=planned_waiting, 3=finishing, 4=done
    bstate = [0] * n_blocks
    producer_core = [-1] * n_blocks
    front = 0          # first block not yet dispatched to Finish
    scan_lo = 0        # smallest index possibly still 0
    assigned_count = 0 # count of blocks >= 1
    finished_count = 0 # count of blocks == 4

    # Track peak pending + in-flight buffers
    in_flight_bufs = 0
    peak_bufs = 0
    peak_buf_bytes = 0
    cur_buf_bytes = 0
    cross_core_xfers = 0
    cross_core_bytes = 0
    hol_stall_samples = 0.0
    t_now = 0.0
    first_finish_done = 0
    last_plan_done_t = 0.0

    # For LPT heuristic: identify heavy blocks by free compressed size (in_bytes)
    heavy_order = [0] * n_blocks  # rank score: larger in_bytes = higher priority

    def pick_plan_block(th: dict) -> int:
        nonlocal scan_lo
        while scan_lo < n_blocks and bstate[scan_lo] != 0:
            scan_lo += 1
        if scan_lo >= n_blocks:
            return -1
        # Enforce reorder window: cannot start any block >= front + window
        limit = min(n_blocks, front + window)
        if scan_lo >= limit:
            return -1
        # Policy selection
        if policy == "fifo" or not has_solo_p:
            return scan_lo
        if policy == "solo_first":
            if not th["is_smt_plan"]:
                return scan_lo
            # SMT-shared Plan worker skips ahead by `gap` blocks past `front` if available
            target = front + gap
            for i in range(max(scan_lo, target), limit):
                if bstate[i] == 0:
                    return i
            # Fall back to scan_lo only if nothing further exists in window
            return scan_lo
        if policy == "solo_first_lpt":
            hi = min(limit, front + max(lookahead, gap + 1))
            if not th["is_smt_plan"]:
                # Solo core takes heaviest block within [scan_lo, hi) if notably large (>55 KiB), else scan_lo
                best_i = scan_lo
                best_sz = in_b[scan_lo]
                for i in range(scan_lo, hi):
                    if bstate[i] == 0 and in_b[i] > best_sz * 1.25 and in_b[i] > 55_000:
                        best_i = i
                        best_sz = in_b[i]
                return best_i
            else:
                # SMT-shared core skips past front+gap and avoids grabbing the heaviest block
                start = max(scan_lo, front + gap)
                best_i = -1
                best_sz = 1 << 60
                for i in range(start, limit):
                    if bstate[i] == 0 and in_b[i] < best_sz:
                        best_i = i
                        best_sz = in_b[i]
                        if best_sz < 46_000:
                            break
                return best_i if best_i >= 0 else scan_lo
        raise ValueError(policy)

    def try_dispatch():
        nonlocal front, assigned_count, in_flight_bufs, peak_bufs, cur_buf_bytes, peak_buf_bytes
        nonlocal cross_core_xfers, cross_core_bytes
        # 1) Advance Finish for ready front blocks (ordered offset assignment!)
        # In homo mode, finish takes precedence over plan.
        # Sort idle Finish-capable threads: dedicated F first, then H.
        made = True
        while made:
            made = False
            if front < n_blocks and bstate[front] == 2:
                # Find idle F or H thread (prefer dedicated F; prefer same core as producer if tie)
                best_tid = -1
                best_score = (9, 9)
                pc = producer_core[front]
                for th in threads:
                    if th["state"] != "idle":
                        continue
                    if th["role"] == "F":
                        sc = (0, 0 if th["core"] == pc else 1)
                    elif th["role"] == "H" and finish_first_homo:
                        sc = (1, 0 if th["core"] == pc else 1)
                    else:
                        continue
                    if sc < best_score:
                        best_score = sc
                        best_tid = th["id"]
                if best_tid >= 0:
                    th = threads[best_tid]
                    blk = front
                    bstate[blk] = 3
                    front += 1
                    xfer_ms = 0.0
                    if th["core"] != pc:
                        cross_core_xfers += 1
                        cross_core_bytes += buf_b[blk]
                        xfer_ms = (buf_b[blk] / 1024.0) * xfer_ns_per_kib / 1e6
                    sync_ms = (sync_us_base if th["role"] == "H" else sync_us_split) / 1000.0
                    th["state"] = "finish"
                    th["blk"] = blk
                    th["rem"] = fin_ms[blk] + xfer_ms + sync_ms
                    th["producer_core"] = pc
                    made = True
                    continue
            # 2) Dispatch Plan to idle P or H threads
            idle_plan = [th for th in threads if th["state"] == "idle" and th["role"] in ("P", "H")]
            if idle_plan:
                if policy != "fifo":
                    # Solo cores always pick before SMT-shared cores!
                    idle_plan.sort(key=lambda t: (1 if t["is_smt_plan"] else 0, t["id"]))
                else:
                    # True unbiased FIFO: SMT-shared threads first (reverse id) or rotated
                    idle_plan.sort(key=lambda t: (-t["id"] if finish_first_homo else t["id"]))
                for th in idle_plan:
                    blk = pick_plan_block(th)
                    if blk < 0:
                        break
                    bstate[blk] = 1
                    producer_core[blk] = th["core"]
                    assigned_count += 1
                    in_flight_bufs += 1
                    cur_buf_bytes += buf_b[blk]
                    if in_flight_bufs > peak_bufs:
                        peak_bufs = in_flight_bufs
                    if cur_buf_bytes > peak_buf_bytes:
                        peak_buf_bytes = cur_buf_bytes
                    sync_ms = (sync_us_base if th["role"] == "H" else sync_us_split) / 1000.0
                    th["state"] = "plan"
                    th["blk"] = blk
                    th["rem"] = plan_ms[blk] + sync_ms
                    made = True
                    break

    def current_rates() -> tuple[list[float], list[bool]]:
        # Count active finishing threads for kernel fault contention scaling
        active_fin = sum(1 for th in threads if th["state"] == "finish")
        # Only f_sys fraction pays kernel fault contention
        k_mult = 1.0 + gamma_k * max(0, active_fin - 1)
        fin_rate_k = 1.0 / (1.0 - f_sys + f_sys * k_mult)

        rates = [0.0] * len(threads)
        overlaps = [False] * len(threads)
        for cid, tids in enumerate(core_threads):
            active = [tid for tid in tids if threads[tid]["state"] != "idle"]
            if len(active) == 1:
                tid = active[0]
                rates[tid] = 1.0 if threads[tid]["state"] == "plan" else fin_rate_k
            elif len(active) == 2:
                t0, t1 = threads[active[0]], threads[active[1]]
                overlaps[active[0]] = True
                overlaps[active[1]] = True
                s0, s1 = t0["state"], t1["state"]
                if s0 == "finish" and s1 == "finish":
                    r = fin_rate_k / alpha_ff
                    rates[active[0]] = r
                    rates[active[1]] = r
                elif s0 == "plan" and s1 == "finish":
                    rates[active[0]] = 1.0 / alpha_pf
                    rates[active[1]] = fin_rate_k / alpha_fp
                elif s0 == "finish" and s1 == "plan":
                    rates[active[0]] = fin_rate_k / alpha_fp
                    rates[active[1]] = 1.0 / alpha_pf
                else:  # plan + plan (shouldn't happen in pinned topologies)
                    rates[active[0]] = 1.0 / alpha_pf
                    rates[active[1]] = 1.0 / alpha_pf
        return rates, overlaps

    # Main event loop
    max_iters = n_blocks * 6 + 100
    iters = 0
    while finished_count < n_blocks:
        iters += 1
        if iters > max_iters:
            raise RuntimeError(f"deadlock detected in {topo.name}/{policy} at front={front}, finished={finished_count}")
        try_dispatch()
        rates, overlaps = current_rates()
        dt = math.inf
        for th in threads:
            if th["state"] != "idle":
                r = rates[th["id"]]
                t_done = th["rem"] / r
                if t_done < dt:
                    dt = t_done
        if not math.isfinite(dt):
            raise RuntimeError(f"no active thread in {topo.name}/{policy} at front={front}, finished={finished_count}")
        # Track HoL stall: dedicated F threads idle while front < n_blocks and bstate[front] != 2
        if front < n_blocks and bstate[front] != 2:
            idle_f = sum(1 for th in threads if th["state"] == "idle" and th["role"] == "F")
            if idle_f > 0:
                hol_stall_samples += dt * idle_f
        t_now += dt
        for th in threads:
            tid = th["id"]
            if th["state"] == "idle":
                th["idle_ms"] += dt
            else:
                th["busy_ms"] += dt
                if th["state"] == "plan":
                    th["plan_busy_ms"] += dt
                else:
                    th["fin_busy_ms"] += dt
                if overlaps[tid]:
                    th["overlap_ms"] += dt
                th["rem"] -= dt * rates[tid]
                if th["rem"] <= 1e-12:
                    blk = th["blk"]
                    if th["state"] == "plan":
                        bstate[blk] = 2
                        last_plan_done_t = t_now
                    else:
                        bstate[blk] = 4
                        finished_count += 1
                        in_flight_bufs -= 1
                        cur_buf_bytes -= buf_b[blk]
                    th["state"] = "idle"
                    th["blk"] = -1

    # Add fixed serial tail + extra thread spawn/join overhead beyond 10T
    extra_t = max(0, topo.n_threads - 10)
    fixed_ms = serial_tail_ms + extra_t * spawn_ms_per_extra
    wall_ms = t_now + fixed_ms
    total_busy_ms = sum(th["busy_ms"] for th in threads)
    plan_busy_ms = sum(th["plan_busy_ms"] for th in threads)
    fin_busy_ms = sum(th["fin_busy_ms"] for th in threads)
    total_overlap_ms = sum(th["overlap_ms"] for th in threads)
    total_idle_ms = sum(th["idle_ms"] for th in threads)
    p_tail_idle_avg = st.mean([t_now - th["busy_ms"] for th in threads if th["role"] in ("P", "H")])
    f_tail_idle_avg = st.mean([t_now - th["busy_ms"] for th in threads if th["role"] in ("F", "H")])
    # Effective SMT throughput efficiency on shared cores
    return {
        "topo": topo.name,
        "threads": topo.n_threads,
        "P": topo.n_plan,
        "F": topo.n_fin,
        "policy": policy,
        "pool_wall_ms": round(t_now, 2),
        "fixed_ms": round(fixed_ms, 2),
        "wall_ms": round(wall_ms, 2),
        "core_ms_busy": round(total_busy_ms, 1),
        "plan_core_ms": round(plan_busy_ms, 1),
        "fin_core_ms": round(fin_busy_ms, 1),
        "overlap_core_ms": round(total_overlap_ms, 1),
        "overlap_pct": round(100.0 * total_overlap_ms / max(total_busy_ms, 1e-9), 1),
        "idle_f_hol_ms": round(hol_stall_samples / max(topo.n_fin, 1), 2),
        "p_idle_avg_ms": round(p_tail_idle_avg, 2),
        "f_idle_avg_ms": round(f_tail_idle_avg, 2),
        "peak_bufs": peak_bufs,
        "peak_buf_mib": round(peak_buf_bytes / 1048576.0, 2),
        "cross_core_pct": round(100.0 * cross_core_xfers / n_blocks, 1),
        "cross_core_mib": round(cross_core_bytes / 1048576.0, 1),
        "plan_tail_after_last_ms": round(t_now - last_plan_done_t, 2),
    }


def main():
    out = {"anchor_i9_v0538": {
        "wall_ms": I9_BASE_WALL_MS, "user_ms": I9_BASE_USER_MS,
        "sys_ms": I9_BASE_SYS_MS, "core_ms": I9_BASE_CORE_MS,
        "dram_gb": 3.254, "minflt": 219041, "serial_tail_ms": I9_SERIAL_TAIL_10T_MS,
    }, "scenarios": {}}

    print("=== ANCHOR CHECK (base_10H at alpha=1.0, gamma_k=0) ===")
    for sname, sc in SCENARIOS.items():
        plan, fin, in_b, buf_b, _ = load_blocks(sc["plan_ms"], sc["fin_ms"])
        base = simulate(make_topologies()[0], plan, fin, in_b, buf_b,
                        f_sys=sc["f_sys"], gamma_k=0.0, xfer_ns_per_kib=0.0,
                        sync_us_base=0.8, l3_win_tax_per_10buf=0.0)
        print(f"  {sname:14s} ({sc['desc']}): wall={base['wall_ms']:6.2f}ms core={base['core_ms_busy']:6.1f}ms xcore={base['cross_core_pct']}%")

    print("\n=== 1. TOPOLOGY COMPARISON (alpha_PF=alpha_FP=1.25, alpha_FF=1.35, priced overheads, FIFO vs solo_first) ===")
    topos_nocliff = make_topologies(cliff8=0.0, cliff9=0.0)
    topos_cliff = make_topologies(cliff8=50.0, cliff9=0.0) # conservative 50ms relief vs archived 64.2ms
    for sname in ("A_fin_heavy", "B_balanced", "C_plan_heavy"):
        sc = SCENARIOS[sname]
        plan, fin, in_b, buf_b, _ = load_blocks(sc["plan_ms"], sc["fin_ms"])
        print(f"\n--- Scenario {sname}: {sc['desc']} ---")
        print(f"{'Topology':24s} {'T':>2s} {'Pol':15s} {'Wall':>7s} {'dBase':>7s} {'CoreMS':>7s} {'dCore':>7s} {'Ovl%':>5s} {'HoL/F':>6s} {'BufM':>5s} {'Cliff=50':>8s}")
        srows = []
        base_wall = base_core = None
        for topo, topoc in zip(topos_nocliff, topos_cliff):
            pols = ["fifo"] if (topo.name == "base_10H" or not any(c == ("P",) for c in topo.cores) or not any(c == ("P", "F") for c in topo.cores)) else ["fifo", "solo_first", "solo_first_lpt"]
            for pol in pols:
                r = simulate(topo, plan, fin, in_b, buf_b, policy=pol, f_sys=sc["f_sys"],
                             alpha_pf=1.25, alpha_fp=1.25, alpha_ff=1.35)
                if base_wall is None:
                    base_wall, base_core = r["wall_ms"], r["core_ms_busy"]
                rc = simulate(topoc, plan, fin, in_b, buf_b, policy=pol, f_sys=sc["f_sys"],
                              alpha_pf=1.25, alpha_fp=1.25, alpha_ff=1.35)
                r["wall_with_cliff50_ms"] = rc["wall_ms"]
                r["delta_base_ms"] = round(r["wall_ms"] - base_wall, 2)
                r["delta_core_ms"] = round(r["core_ms_busy"] - base_core, 1)
                srows.append(r)
                print(f"{r['topo']:24s} {r['threads']:2d} {r['policy']:15s} {r['wall_ms']:7.2f} {r['delta_base_ms']:+7.2f} {r['core_ms_busy']:7.1f} {r['delta_core_ms']:+7.1f} {r['overlap_pct']:5.1f} {r['idle_f_hol_ms']:6.2f} {r['peak_buf_mib']:5.1f} {rc['wall_ms']:8.2f}")
        out["scenarios"][sname] = srows

    print("\n=== 2. GUARD SCENARIO: text/random (90:10 Plan-dominated) ===")
    sc = SCENARIOS["G_text_guard"]
    plan, fin, in_b, buf_b, _ = load_blocks(sc["plan_ms"], sc["fin_ms"])
    grows = []
    bw = None
    for topo in topos_nocliff:
        if topo.name not in ("base_10H", "10P+4F_smt", "10P+6F_smt", "10P+8F_smt", "10P+10F_smt", "8P_solo+4F_2FF"):
            continue
        for pol in (["fifo"] if topo.name in ("base_10H", "10P+10F_smt", "8P_solo+4F_2FF") else ["fifo", "solo_first"]):
            r = simulate(topo, plan, fin, in_b, buf_b, policy=pol, f_sys=sc["f_sys"],
                         alpha_pf=1.25, alpha_fp=1.25, alpha_ff=1.35)
            if bw is None: bw = r["wall_ms"]
            r["ratio"] = round(r["wall_ms"] / bw, 4)
            grows.append(r)
            print(f"  {r['topo']:24s} {r['policy']:12s} wall={r['wall_ms']:6.2f}ms ratio={r['ratio']:.4f} ovl={r['overlap_pct']:4.1f}% core={r['core_ms_busy']:6.1f}")
    out["guard_text_90_10"] = grows

    print("\n=== 3. SMT EFFICIENCY FALSIFICATION SWEEP (alpha_PF = alpha_FP = alpha; eta_smt = 2/alpha - 1) ===")
    sweep = {}
    alphas = [1.00, 1.15, 1.25, 1.35, 1.45, 1.55, 1.65, 1.75, 1.85, 2.00]
    for sname in ("A_fin_heavy", "B_balanced", "C_plan_heavy"):
        sc = SCENARIOS[sname]
        plan, fin, in_b, buf_b, _ = load_blocks(sc["plan_ms"], sc["fin_ms"])
        sweep[sname] = {}
        print(f"\n--- {sname} (vs base 127.09ms; 5% PROMOTE <= 120.74ms) ---")
        header = "alpha (eta)  | " + " | ".join(f"{n:>14s}" for n in ("10P+4F fifo", "10P+4F solo1", "10P+6F solo1", "10P+8F solo1", "10P+10F fifo", "8P+4F_2FF c50"))
        print(header)
        for a in alphas:
            eta = 2.0 / a - 1.0
            vals = []
            for lbl, tname, pol, c8 in (
                ("10P+4F fifo", "10P+4F_smt", "fifo", 0.0),
                ("10P+4F solo1", "10P+4F_smt", "solo_first", 0.0),
                ("10P+6F solo1", "10P+6F_smt", "solo_first", 0.0),
                ("10P+8F solo1", "10P+8F_smt", "solo_first", 0.0),
                ("10P+10F fifo", "10P+10F_smt", "fifo", 0.0),
                ("8P+4F_2FF c50", "8P_solo+4F_2FF", "fifo", 50.0),
            ):
                topo = [t for t in make_topologies(cliff8=c8) if t.name == tname][0]
                r = simulate(topo, plan, fin, in_b, buf_b, policy=pol, f_sys=sc["f_sys"],
                             alpha_pf=a, alpha_fp=a, alpha_ff=a)
                vals.append(f"{r['wall_ms']:6.2f} ({r['wall_ms']/I9_BASE_WALL_MS:.2f}x)")
                sweep[sname].setdefault(lbl, []).append({"alpha": a, "eta_smt": round(eta, 3), "wall_ms": r["wall_ms"], "core_ms": r["core_ms_busy"], "overlap_pct": r["overlap_pct"]})
            print(f"{a:4.2f} ({eta:+.2f}) | " + " | ".join(f"{v:>14s}" for v in vals))
    out["smt_sweep"] = sweep

    print("\n=== 4. SENSITIVITY TO KERNEL FAULT CONTENTION (gamma_k) & TRANSFER TAX (xfer_ns_per_kib) ===")
    sc = SCENARIOS["B_balanced"]
    plan, fin, in_b, buf_b, _ = load_blocks(sc["plan_ms"], sc["fin_ms"])
    sens = []
    t10p6 = [t for t in topos_nocliff if t.name == "10P+6F_smt"][0]
    for gk in (0.0, 0.015, 0.04, 0.08):
        for xfer in (0.0, 5.0, 15.0, 30.0):
            r = simulate(t10p6, plan, fin, in_b, buf_b, policy="solo_first", f_sys=sc["f_sys"],
                         alpha_pf=1.25, alpha_fp=1.25, gamma_k=gk, xfer_ns_per_kib=xfer)
            sens.append({"gamma_k": gk, "xfer_ns_per_kib": xfer, "wall_ms": r["wall_ms"], "core_ms": r["core_ms_busy"], "fin_core_ms": r["fin_core_ms"]})
    out["sensitivity_B_10P6F"] = sens
    for row in sens:
        if row["xfer_ns_per_kib"] in (0.0, 15.0, 30.0):
            print(f"  gamma_k={row['gamma_k']:.3f} xfer={row['xfer_ns_per_kib']:4.1f} ns/KiB -> wall={row['wall_ms']:6.2f}ms fin_core={row['fin_core_ms']:6.1f}ms total_core={row['core_ms']:6.1f}ms")

    print("\n=== 5. ASYMMETRIC INTERFERENCE (alpha_PF != alpha_FP) on Scenario B 10P+6F solo_first ===")
    asym = []
    for apf in (1.10, 1.25, 1.40, 1.60, 1.80):
        row = []
        for afp in (1.10, 1.25, 1.40, 1.60, 1.80):
            r = simulate(t10p6, plan, fin, in_b, buf_b, policy="solo_first", f_sys=sc["f_sys"],
                         alpha_pf=apf, alpha_fp=afp)
            asym.append({"alpha_PF": apf, "alpha_FP": afp, "wall_ms": r["wall_ms"], "core_ms": r["core_ms_busy"], "overlap_pct": r["overlap_pct"]})
            row.append(f"{r['wall_ms']:6.1f}")
        print(f"  aPF={apf:.2f} | aFP=" + " / ".join(row))
    out["asymmetric_B_10P6F"] = asym

    print("\n=== 6. SOLO-FIRST GAP & WINDOW ABLATION (Scenario B 10P+4F & 10P+6F, alpha_PF=1.60, alpha_FP=1.20) ===")
    hol_abl = []
    for tname in ("10P+4F_smt", "10P+6F_smt", "10P+8F_smt"):
        topo = [t for t in topos_nocliff if t.name == tname][0]
        for win in (16, 24, 40):
            r_fifo = simulate(topo, plan, fin, in_b, buf_b, policy="fifo", window=win,
                              f_sys=sc["f_sys"], alpha_pf=1.60, alpha_fp=1.20)
            for gap in (1, 2, 4, 8):
                r_sf = simulate(topo, plan, fin, in_b, buf_b, policy="solo_first", window=win, gap=gap,
                                f_sys=sc["f_sys"], alpha_pf=1.60, alpha_fp=1.20)
                d = round(r_sf["wall_ms"] - r_fifo["wall_ms"], 2)
                hol_abl.append({
                    "topo": tname, "window": win, "gap": gap,
                    "fifo_wall_ms": r_fifo["wall_ms"], "solo_first_wall_ms": r_sf["wall_ms"],
                    "delta_ms": d, "fifo_hol_ms": r_fifo["idle_f_hol_ms"], "sf_hol_ms": r_sf["idle_f_hol_ms"],
                    "peak_buf_mib": r_sf["peak_buf_mib"],
                })
                if gap in (2, 4) and win in (16, 40):
                    print(f"  {tname:11s} W={win:2d} G={gap}: fifo={r_fifo['wall_ms']:6.2f}ms (HoL={r_fifo['idle_f_hol_ms']:5.2f}) | solo1={r_sf['wall_ms']:6.2f}ms (HoL={r_sf['idle_f_hol_ms']:5.2f}) | delta={d:+6.2f}ms buf={r_sf['peak_buf_mib']:4.1f}MiB")
    out["hol_gap_window_ablation"] = hol_abl

    OUT_JSON.write_text(json.dumps(out, indent=2) + "\n")
    print(f"\nWrote {OUT_JSON}")


if __name__ == "__main__":
    main()
