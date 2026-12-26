#!/usr/bin/env python3
"""Continuous-time, two-sided, per-core-paired SMT event-driven replay and priced model.

Uses real 29ce1ebc Wikidata x4 per-block telemetry (data/wd-x4-blocks.csv), strips the
4.0 ms Linux CFS scheduler quantum artifact (with raw min-of-4 kept as a sensitivity check),
calibrates to archived i9-10900K Plan:Finish scenarios anchored to v0.5.38 (125.77 ms /
1,209.2 core-ms / 9.61 busy cores), and models:
  - Separate alpha_plan and beta_finish on the F paired physical cores (10-F cores stay solo!)
  - E_smt = 1/alpha_plan + 1/beta_finish in [1.0, 2.0]
  - Six scheduling/dataflow protocols enforcing exact ordered prefix offsets
  - Window backpressure, tiny-block inline fast-path (stopping 900 KiB s.ll pool leakage),
    and full itemized pricing (magic_scan, serial valid(), locks/futex, cross-core Buffer
    transfer HITM, L3-displacement DRAM spill, VMA/RFO contention, tail idle).
"""
import argparse
import csv
import json
import math
import statistics
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Block:
    idx: int
    is_open: bool
    plan_w: float       # normalized weight summing to 1.0 over all blocks
    finish_w: float     # normalized weight summing to 1.0 over all blocks
    used_bytes: int     # prog_heap + tape (actual bytes transferred to Finish)
    pre_cap: int        # raw allocated pre capacity (without tiny_inline fix)
    out_bytes: int


def load_blocks(csv_path: Path, dequantize: bool = True) -> list[Block]:
    with open(csv_path) as f:
        rows = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f)]
    n = len(rows)
    u = n // 4
    raw = []
    for i in range(n):
        c = i % u
        ps = [rows[c + k * u]["plan_ns"] / 1e6 for k in range(4)]
        fs = [rows[c + k * u]["finish_fresh_ns"] / 1e6 for k in range(4)]
        p = min(ps)
        if dequantize and rows[i]["is_program"] == 1 and p > 3.8:
            p -= 4.0
        ff = min(fs)
        used = rows[i]["prog_heap_bytes"] + rows[i]["tape_bytes"]
        raw.append((i, rows[i]["is_program"] == 1, p, ff, used, rows[i]["pre_cap"], rows[i]["out_bytes"]))
    sp = sum(x[2] for x in raw)
    sf = sum(x[3] for x in raw)
    return [
        Block(idx=x[0], is_open=x[1], plan_w=x[2] / sp, finish_w=x[3] / sf,
              used_bytes=x[4], pre_cap=x[5], out_bytes=x[6])
        for x in raw
    ]


SCENARIOS = {
    # Anchored to v0.5.38: ~125.77 ms wall, 1209.2 core-ms, magic_scan=2.4ms, serial_valid=0.6ms
    "A_finish_heavy": (675.0, 505.0),   # 57.2:42.8 (v0.5.33 stage-counters Finish=509ms)
    "B_central":      (775.0, 405.0),   # 65.7:34.3 (central v0.5.38 estimate)
    "C_plan_heavy":   (950.0, 230.0),   # 80.5:19.5 (matches VM 80:20 / Finish-halved)
    "G_text_guard":   (1062.0, 118.0),  # 90.0:10.0 (Plan-heavy guard corpus proxy)
}


def rates_from_esmt(e_smt: float, rho: float) -> tuple[float, float] | None:
    """Given E_smt = r_p + r_f and rho = beta/alpha = r_p/r_f, return (r_p, r_f).
    Requires 0 < r_p <= 1.0 and 0 < r_f <= 1.0 (co-running cannot speed up a solo thread)."""
    r_f = e_smt / (1.0 + rho)
    r_p = rho * r_f
    if r_p > 1.0001 or r_f > 1.0001 or r_p <= 0 or r_f <= 0:
        return None
    return min(r_p, 1.0), min(r_f, 1.0)


@dataclass
class SimResult:
    protocol: str
    f_workers: int
    window: int
    decode_ms: float
    plan_busy_ms: float
    finish_busy_ms: float
    plan_solo_ms: float
    plan_paired_ms: float
    finish_solo_ms: float
    finish_paired_ms: float
    plan_idle_ms: float
    finish_idle_ms: float
    locks: int
    handoffs_same_core: int
    handoffs_cross_core: int
    handoffs_inline: int
    hitm_mib: float
    peak_live_bufs: int
    peak_live_mib: float
    avg_live_mib: float
    peak_precap_mib: float
    avg_conc_finish: float
    window_stalls: int
    max_ready_q: int
    tail_drain_ms: float


def simulate(
    blocks: list[Block],
    plan_total_ms: float,
    finish_total_ms: float,
    protocol: str,
    f_workers: int,
    window: int,
    r_p: float,
    r_f: float,
    tiny_inline: bool = False,
    two_lock_per_job: bool = False,
    backpressure: str = "live_buf",
    byte_cap_mib: float = 0.0,
) -> SimResult:
    """Exact continuous-time event-driven simulator on P=10 physical cores.

    Protocols:
      - base_homo10: 10 homogeneous workers, Finish-first at front, window=40
      - global_fifo_strict: 10P + F_smt, strict Finish-only, front-only peel
      - global_fifo_elastic: 10P + F_smt, Plan helps front when window full or next==N
      - peel_lpt_elastic: 10P + F_smt, peel all contiguous planned blocks, LPT ready
      - sibling_affine_elastic: 10P + F_smt, peel all, prefer own-core ready block
      - sibling_affine_solo_protect: same, solo Plan cores (c>=F) only help at end/full

    Backpressure modes:
      - index_peel: st.next - front < window (BROKEN under peel_all — lets st.ready grow unbounded!)
      - live_buf: in_flight_plan + live_bufs < window (strictly bounds live Buffer count!)
      - open_live_buf: in_flight_open_or_plan + live_open_bufs < window (counts only Open Buffers)
    """
    n = len(blocks)
    p_cores = 10
    p_rem = [b.plan_w * plan_total_ms for b in blocks]
    f_rem = [b.finish_w * finish_total_ms for b in blocks]
    # Note: tiny_inline executes Finish immediately on Plan core with 0 extra handoff
    inline_mask = [tiny_inline and (not b.is_open) for b in blocks]

    is_homo = (protocol == "base_homo10")
    elastic = protocol not in ("global_fifo_strict",)
    peel_all = protocol in ("peel_lpt_elastic", "sibling_affine_elastic", "sibling_affine_solo_protect")
    sibling_pref = protocol in ("sibling_affine_elastic", "sibling_affine_solo_protect")
    solo_protect = (protocol == "sibling_affine_solo_protect")
    f_count = 0 if is_homo else f_workers

    # Core state: plan_job[c] = (blk_idx, rem) or None; fin_job[c] = (blk_idx, rem, producer_core) or None
    # On base_homo10, a single worker per core runs either plan or finish (never both).
    plan_job = [None] * p_cores
    fin_job = [None] * p_cores

    next_idx = 0
    front = 0
    peel_idx = 0
    planned = [False] * n
    producer = [-1] * n
    pending_buf = [False] * n      # buffer created, waiting to be assigned Finish
    peeled_ready: list[int] = []   # indices < peel_idx with pending_buf[i] == True
    done = [False] * n
    done_count = 0
    last_plan_done_t = 0.0

    # Accounting
    t = 0.0
    plan_solo_ms = 0.0
    plan_paired_ms = 0.0
    finish_solo_ms = 0.0
    finish_paired_ms = 0.0
    plan_idle_ms = 0.0
    finish_idle_ms = 0.0
    live_mib_time = 0.0
    conc_fin_time = 0.0
    peak_live_bufs = 0
    peak_live_mib = 0.0
    peak_precap_mib = 0.0
    live_bufs = 0
    live_bytes = 0
    precap_bytes = 0
    locks = 0
    same_core = 0
    cross_core = 0
    inline_cnt = 0
    hitm_bytes = 0
    window_stalls = 0
    max_ready_q = 0
    stalled_core = [False] * p_cores

    def add_live(i: int):
        nonlocal live_bufs, live_bytes, precap_bytes, peak_live_bufs, peak_live_mib, peak_precap_mib
        live_bufs += 1
        live_bytes += blocks[i].used_bytes
        precap_bytes += blocks[i].used_bytes if (tiny_inline and not blocks[i].is_open) else blocks[i].pre_cap
        if live_bufs > peak_live_bufs:
            peak_live_bufs = live_bufs
        lm = live_bytes / 1048576.0
        if lm > peak_live_mib:
            peak_live_mib = lm
        pm = precap_bytes / 1048576.0
        if pm > peak_precap_mib:
            peak_precap_mib = pm

    def rem_live(i: int):
        nonlocal live_bufs, live_bytes, precap_bytes
        live_bufs -= 1
        live_bytes -= blocks[i].used_bytes
        precap_bytes -= blocks[i].used_bytes if (tiny_inline and not blocks[i].is_open) else blocks[i].pre_cap

    def advance_peel():
        nonlocal peel_idx, front, max_ready_q
        if peel_all:
            while peel_idx < n and planned[peel_idx]:
                if pending_buf[peel_idx]:
                    peeled_ready.append(peel_idx)
                peel_idx += 1
            front = peel_idx
        else:
            # Strict front-only peel (like candidate_smt.rs)
            while front < n and planned[front] and not pending_buf[front]:
                front += 1
            if front < n and planned[front] and pending_buf[front]:
                if front not in peeled_ready:
                    peeled_ready.append(front)
            peel_idx = max(peel_idx, front)
        if len(peeled_ready) > max_ready_q:
            max_ready_q = len(peeled_ready)

    def in_flight_plans() -> int:
        return sum(1 for pj in plan_job if pj is not None and pj[0] >= 0)

    def window_allows() -> bool:
        if backpressure == "index_peel":
            return (next_idx - front) < window
        if backpressure == "live_buf":
            ok = (in_flight_plans() + live_bufs) < window
        else:
            ok = (next_idx - done_count) < window
        if ok and byte_cap_mib > 0.0 and live_bufs >= p_cores:
            ok = (live_bytes / 1048576.0) < byte_cap_mib
        return ok

    def pick_finish(core: int, is_plan_helper: bool) -> int | None:
        if not peeled_ready:
            return None
        win_full = not window_allows()
        if is_homo or not peel_all:
            # Always take front (oldest peeled)
            idx = peeled_ready.pop(0)
            return idx
        if sibling_pref and not is_plan_helper:
            # Paired Finish sibling prefers ready block produced on its own core
            for k, bidx in enumerate(peeled_ready):
                if producer[bidx] == core:
                    return peeled_ready.pop(k)
        if protocol == "peel_lpt_elastic" and not win_full:
            # Longest ready Finish first (keeps tail balanced)
            best_k = max(range(len(peeled_ready)), key=lambda k: f_rem[peeled_ready[k]])
            return peeled_ready.pop(best_k)
        return peeled_ready.pop(0)

    def assign_all():
        nonlocal next_idx, locks, same_core, cross_core, front, window_stalls
        advance_peel()
        if is_homo:
            for c in range(p_cores):
                if plan_job[c] is not None or fin_job[c] is not None:
                    continue
                # Finish takes precedence at front
                bidx = pick_finish(c, is_plan_helper=False)
                if bidx is not None:
                    pending_buf[bidx] = False
                    fin_job[c] = [bidx, f_rem[bidx], producer[bidx]]
                    if producer[bidx] == c:
                        same_core += 1
                    else:
                        cross_core += 1
                        nonlocal hitm_bytes
                        hitm_bytes += blocks[bidx].used_bytes
                    advance_peel()
                    locks += 2 if two_lock_per_job else 1
                elif next_idx < n and window_allows():
                    bidx = next_idx
                    next_idx += 1
                    plan_job[c] = [bidx, p_rem[bidx] + (f_rem[bidx] if inline_mask[bidx] else 0.0)]
                    stalled_core[c] = False
                    locks += 2 if two_lock_per_job else 1
                elif next_idx < n:
                    if not stalled_core[c]:
                        window_stalls += 1
                        stalled_core[c] = True
            return

        # 10P + F_smt: assign Finish siblings first (so paired cores get preferred local blocks)
        for c in range(f_count):
            if fin_job[c] is None:
                bidx = pick_finish(c, is_plan_helper=False)
                if bidx is not None:
                    pending_buf[bidx] = False
                    fin_job[c] = [bidx, f_rem[bidx], producer[bidx]]
                    if producer[bidx] == c:
                        same_core += 1
                    else:
                        cross_core += 1
                        hitm_bytes += blocks[bidx].used_bytes
                    advance_peel()
                    locks += 2 if two_lock_per_job else 1

        # Assign Plan cores (0..9)
        for c in range(p_cores):
            if plan_job[c] is not None:
                continue
            if next_idx < n and window_allows():
                bidx = next_idx
                next_idx += 1
                plan_job[c] = [bidx, p_rem[bidx] + (f_rem[bidx] if inline_mask[bidx] else 0.0)]
                stalled_core[c] = False
                locks += 2 if two_lock_per_job else 1
                continue
            # Elastic help Finish when window full OR all blocks already assigned to Plan
            win_full = (next_idx < n and not window_allows())
            tail_help = (next_idx == n)
            if elastic and peeled_ready:
                can_help = tail_help or win_full
                if solo_protect and c >= f_count and not (tail_help or win_full):
                    can_help = False
                if is_homo is False and fin_job[c] is not None and not win_full:
                    # Core already running Finish on sibling; still allow tail help if no more Plan
                    can_help = tail_help
                if can_help:
                    # Avoid double-counting a core helping Finish while its sibling is free:
                    # run on the Plan slot (if solo core, or paired sibling also busy).
                    if not (c < f_count and fin_job[c] is None):
                        bidx = pick_finish(c, is_plan_helper=True)
                        if bidx is not None:
                            pending_buf[bidx] = False
                            # Borrow plan_job tagged with negative -(bidx+1) to distinguish Finish-on-Plan
                            plan_job[c] = [-(bidx + 1), f_rem[bidx]]
                            if producer[bidx] == c:
                                same_core += 1
                            else:
                                cross_core += 1
                                hitm_bytes += blocks[bidx].used_bytes
                            advance_peel()
                            locks += 2 if two_lock_per_job else 1
                            continue
            if next_idx < n and not stalled_core[c]:
                window_stalls += 1
                stalled_core[c] = True

    assign_all()
    max_iters = n * 10 + 1000
    iters = 0
    while done_count < n:
        iters += 1
        assert iters < max_iters, f"deadlock in {protocol} F={f_workers} W={window} done={done_count}/{n} next={next_idx} front={front}"
        # Find earliest completion dt across all cores
        dt = float("inf")
        rates_p = [0.0] * p_cores
        rates_f = [0.0] * p_cores
        for c in range(p_cores):
            has_p = plan_job[c] is not None
            has_f = fin_job[c] is not None
            if has_p and has_f:
                rp, rf = r_p, r_f
            elif has_p:
                rp, rf = 1.0, 0.0
            elif has_f:
                rp, rf = 0.0, 1.0
            else:
                rp, rf = 0.0, 0.0
            rates_p[c] = rp
            rates_f[c] = rf
            if has_p:
                d = plan_job[c][1] / rp
                if d < dt:
                    dt = d
            if has_f:
                d = fin_job[c][1] / rf
                if d < dt:
                    dt = d
        assert math.isfinite(dt) and dt >= 0.0, f"bad dt={dt}"

        # Advance state and accounting by dt
        t += dt
        conc_f = 0
        for c in range(p_cores):
            has_p = plan_job[c] is not None
            has_f = fin_job[c] is not None
            if has_p:
                is_elastic_fin = (plan_job[c][0] < 0)
                if is_elastic_fin:
                    conc_f += 1
                    if has_f:
                        finish_paired_ms += dt
                    else:
                        finish_solo_ms += dt
                else:
                    if has_f:
                        plan_paired_ms += dt
                    else:
                        plan_solo_ms += dt
                plan_job[c][1] -= dt * rates_p[c]
            else:
                plan_idle_ms += dt
            if c < f_count:
                if has_f:
                    conc_f += 1
                    if has_p:
                        finish_paired_ms += dt
                    else:
                        finish_solo_ms += dt
                    fin_job[c][1] -= dt * rates_f[c]
                else:
                    finish_idle_ms += dt
            elif has_f:
                # base_homo10 Finish job
                conc_f += 1
                finish_solo_ms += dt
                fin_job[c][1] -= dt * rates_f[c]
        live_mib_time += (live_bytes / 1048576.0) * dt
        conc_fin_time += conc_f * dt

        # Complete finished jobs (epsilon tolerance for float precision)
        eps = 1e-11
        for c in range(p_cores):
            if fin_job[c] is not None and fin_job[c][1] <= eps:
                bidx = fin_job[c][0]
                fin_job[c] = None
                rem_live(bidx)
                done[bidx] = True
                done_count += 1
                locks += 1 if two_lock_per_job else 0
            if plan_job[c] is not None and plan_job[c][1] <= eps:
                tag = plan_job[c][0]
                plan_job[c] = None
                if tag < 0:
                    bidx = -(tag + 1)
                    rem_live(bidx)
                    done[bidx] = True
                    done_count += 1
                    locks += 1 if two_lock_per_job else 0
                else:
                    bidx = tag
                    planned[bidx] = True
                    producer[bidx] = c
                    last_plan_done_t = t
                    locks += 1 if two_lock_per_job else 0
                    if inline_mask[bidx]:
                        done[bidx] = True
                        done_count += 1
                        inline_cnt += 1
                    else:
                        pending_buf[bidx] = True
                        add_live(bidx)
        advance_peel()
        assign_all()

    return SimResult(
        protocol=protocol,
        f_workers=f_workers,
        window=window,
        decode_ms=t,
        plan_busy_ms=plan_solo_ms + plan_paired_ms,
        finish_busy_ms=finish_solo_ms + finish_paired_ms,
        plan_solo_ms=plan_solo_ms,
        plan_paired_ms=plan_paired_ms,
        finish_solo_ms=finish_solo_ms,
        finish_paired_ms=finish_paired_ms,
        plan_idle_ms=plan_idle_ms,
        finish_idle_ms=finish_idle_ms,
        locks=locks,
        handoffs_same_core=same_core,
        handoffs_cross_core=cross_core,
        handoffs_inline=inline_cnt,
        hitm_mib=hitm_bytes / 1048576.0,
        peak_live_bufs=peak_live_bufs,
        peak_live_mib=peak_live_mib,
        avg_live_mib=live_mib_time / t if t > 0 else 0.0,
        peak_precap_mib=peak_precap_mib,
        avg_conc_finish=conc_fin_time / t if t > 0 else 0.0,
        window_stalls=window_stalls,
        max_ready_q=max_ready_q,
        tail_drain_ms=t - last_plan_done_t,
    )


def price_result(
    res: SimResult,
    base: SimResult,
    magic_scan_ms: float = 2.40,
    serial_valid_ms: float = 0.60,
    sync_us_per_lock: float = 0.40,
    hitm_us_per_mib: float = 120.0,
    l3_spill_ms_per_mib: float = 0.80,
    vma_ms_per_writer: float = 0.35,
) -> dict:
    # Charge deltas relative to base (base calibrated to 125.77 ms on i9)
    sync_ms = (res.locks - base.locks) * sync_us_per_lock / 1000.0
    hitm_ms = (res.hitm_mib - base.hitm_mib) * hitm_us_per_mib / 1000.0 / 10.0  # amortized over active bandwidth
    # Charge L3 spill only above base's avg live buffer MiB (or reward lower avg live MiB)
    l3_spill_ms = (res.avg_live_mib - base.avg_live_mib) * l3_spill_ms_per_mib
    vma_ms = max(0.0, res.avg_conc_finish - base.avg_conc_finish) * vma_ms_per_writer
    total_tax = sync_ms + hitm_ms + l3_spill_ms + vma_ms
    raw_wall = magic_scan_ms + serial_valid_ms + res.decode_ms
    priced_wall = raw_wall + total_tax
    base_wall = magic_scan_ms + serial_valid_ms + base.decode_ms
    return {
        "base_wall_ms": round(base_wall, 3),
        "raw_wall_ms": round(raw_wall, 3),
        "priced_wall_ms": round(priced_wall, 3),
        "gain_ms": round(base_wall - priced_wall, 3),
        "ratio": round(priced_wall / base_wall, 4),
        "sync_ms": round(sync_ms, 3),
        "hitm_ms": round(hitm_ms, 3),
        "l3_spill_ms": round(l3_spill_ms, 3),
        "vma_ms": round(vma_ms, 3),
        "tax_ms": round(total_tax, 3),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--csv", default="research/composition-probes/direct-plan-finish-smt-protocol/data/wd-x4-blocks.csv")
    ap.add_argument("--out", default="research/composition-probes/direct-plan-finish-smt-protocol/results/replay-summary.json")
    args = ap.parse_args()

    blocks_dq = load_blocks(Path(args.csv), dequantize=True)
    blocks_raw = load_blocks(Path(args.csv), dequantize=False)

    summary = {"baseline": {}, "protocol_cmp": {}, "window_sweep": {}, "esmt_sweep": {}, "breakeven": {}, "sensitivity": {}}

    # 1. Baseline validation (base_homo10, window=40)
    print("=== 1. BASELINE VALIDATION (base_homo10, window=40, dq vs raw_min4) ===")
    base_dq = {}
    for name, (pm, fm) in SCENARIOS.items():
        b_dq = simulate(blocks_dq, pm, fm, "base_homo10", 0, 40, 1.0, 1.0, tiny_inline=False, two_lock_per_job=True)
        b_raw = simulate(blocks_raw, pm, fm, "base_homo10", 0, 40, 1.0, 1.0, tiny_inline=False, two_lock_per_job=True)
        base_dq[name] = b_dq
        summary["baseline"][name] = {
            "dq_wall_ms": round(3.0 + b_dq.decode_ms, 2),
            "raw_wall_ms": round(3.0 + b_raw.decode_ms, 2),
            "avg_live_mib": round(b_dq.avg_live_mib, 2),
            "peak_live_mib": round(b_dq.peak_live_mib, 2),
            "peak_precap_mib": round(b_dq.peak_precap_mib, 2),
            "cross_core": b_dq.handoffs_cross_core,
            "avg_conc_finish": round(b_dq.avg_conc_finish, 2),
            "locks": b_dq.locks,
        }
        print(f"  {name:16s}: dq={3.0+b_dq.decode_ms:6.2f}ms raw={3.0+b_raw.decode_ms:6.2f}ms | avg_buf={b_dq.avg_live_mib:4.2f}MiB peak={b_dq.peak_live_mib:5.2f}MiB precap={b_dq.peak_precap_mib:5.2f}MiB | cross={b_dq.handoffs_cross_core}/1724 | avg_conc_F={b_dq.avg_conc_finish:.2f}")

    # 2. Protocol comparison at B_central, F=6, W=24, E_smt=1.35 (rho=1.0 -> r_p=r_f=0.675 -> alpha=beta=1.481)
    print("\n=== 2. PROTOCOL COMPARISON (B_central 775P/405F, F=6, W=24, E_smt=1.35, rho=1.0) ===")
    protocols = [
        ("global_fifo_strict", False, True),
        ("global_fifo_strict", True, False),
        ("global_fifo_elastic", False, True),
        ("global_fifo_elastic", True, False),
        ("peel_lpt_elastic", True, False),
        ("sibling_affine_elastic", True, False),
        ("sibling_affine_solo_protect", True, False),
    ]
    r_p, r_f = rates_from_esmt(1.35, 1.0)
    b = base_dq["B_central"]
    rows_p = []
    for proto, ti, tl in protocols:
        res = simulate(blocks_dq, 775.0, 405.0, proto, 6, 24, r_p, r_f, tiny_inline=ti, two_lock_per_job=tl)
        pr = price_result(res, b)
        label = f"{proto}{'+inline+1lk' if ti and not tl else '+2lk'}"
        rows_p.append((label, res, pr))
        print(f"  {label:40s}: wall={pr['priced_wall_ms']:6.2f}ms ({pr['ratio']:.3f}x) | raw={pr['raw_wall_ms']:6.2f}ms tax={pr['tax_ms']:+5.2f} | same/cross/inl={res.handoffs_same_core:3d}/{res.handoffs_cross_core:3d}/{res.handoffs_inline:3d} | avgB={res.avg_live_mib:4.2f} pkPC={res.peak_precap_mib:4.1f} | lk={res.locks} st={res.window_stalls} tail={res.tail_drain_ms:4.2f}")
    summary["protocol_cmp"]["B_central_F6_W24_E135"] = [
        {"label": l, "priced": pr, "same": r.handoffs_same_core, "cross": r.handoffs_cross_core,
         "inline": r.handoffs_inline, "hitm_mib": round(r.hitm_mib, 1),
         "avg_live_mib": round(r.avg_live_mib, 2), "peak_live_mib": round(r.peak_live_mib, 2),
         "peak_precap_mib": round(r.peak_precap_mib, 2), "locks": r.locks,
         "window_stalls": r.window_stalls, "tail_drain_ms": round(r.tail_drain_ms, 2)}
        for l, r, pr in rows_p
    ]

    # 3. Window backpressure sweep (B_central, F=6, E_smt=1.35, sibling_affine_elastic vs global_fifo_elastic)
    print("\n=== 3. WINDOW SWEEP (B_central, F=6, E_smt=1.35, tiny_inline+1lk) ===")
    ws_out = []
    for w in [10, 12, 16, 20, 24, 32, 40, 64]:
        for proto in ["global_fifo_elastic", "sibling_affine_elastic"]:
            res = simulate(blocks_dq, 775.0, 405.0, proto, 6, w, r_p, r_f, tiny_inline=True, two_lock_per_job=False)
            pr = price_result(res, b)
            ws_out.append({"proto": proto, "window": w, **pr,
                           "same": res.handoffs_same_core, "cross": res.handoffs_cross_core,
                           "avg_live_mib": round(res.avg_live_mib, 2),
                           "peak_live_mib": round(res.peak_live_mib, 2),
                           "peak_precap_mib": round(res.peak_precap_mib, 2),
                           "stalls": res.window_stalls})
        r_g = [x for x in ws_out if x["window"] == w and x["proto"] == "global_fifo_elastic"][0]
        r_s = [x for x in ws_out if x["window"] == w and x["proto"] == "sibling_affine_elastic"][0]
        print(f"  W={w:2d}: global={r_g['priced_wall_ms']:6.2f}ms (buf={r_g['avg_live_mib']:4.2f}/{r_g['peak_live_mib']:5.2f}MiB st={r_g['stalls']:3d}) | sib={r_s['priced_wall_ms']:6.2f}ms (same={r_s['same']:3d}/{r_s['same']+r_s['cross']:3d} buf={r_s['avg_live_mib']:4.2f}/{r_s['peak_live_mib']:5.2f}MiB st={r_s['stalls']:3d})")
    summary["window_sweep"] = ws_out

    # 4. E_smt x F uncertainty matrix (sibling_affine_elastic, W=24, tiny_inline+1lk) across A/B/C/G
    print("\n=== 4. E_smt x F UNCERTAINTY MATRIX (sibling_affine_elastic, W=24, tiny_inline+1lk, rho=1.0) ===")
    esmt_vals = [1.00, 1.10, 1.20, 1.25, 1.30, 1.35, 1.40, 1.50, 1.60]
    f_vals = [2, 4, 6, 8, 10]
    for sname in ["A_finish_heavy", "B_central", "C_plan_heavy", "G_text_guard"]:
        pm, fm = SCENARIOS[sname]
        bs = base_dq[sname]
        print(f"\n  Scenario {sname} (P={pm:.0f}, F={fm:.0f}, base={3.0+bs.decode_ms:.2f}ms):")
        hdr = "    E_smt  | " + " | ".join(f"  F={f:2d}  " for f in f_vals)
        print(hdr)
        grid = {}
        for e in esmt_vals:
            rp, rf = rates_from_esmt(e, 1.0)
            line = f"    {e:5.2f}  | "
            cells = []
            for f in f_vals:
                res = simulate(blocks_dq, pm, fm, "sibling_affine_elastic", f, 24, rp, rf, tiny_inline=True, two_lock_per_job=False)
                pr = price_result(res, bs)
                grid[f"E{e:.2f}_F{f}"] = pr
                cells.append(f"{pr['priced_wall_ms']:6.1f} ")
            print(line + " | ".join(cells))
        summary["esmt_sweep"][sname] = grid

    # 5. Break-even E_smt* (bisection) for each scenario, F, and rho
    print("\n=== 5. BREAK-EVEN E_smt* (below which 10P+F_smt LOSES to base_homo10!) ===")
    for sname in ["A_finish_heavy", "B_central", "C_plan_heavy", "G_text_guard"]:
        pm, fm = SCENARIOS[sname]
        bs = base_dq[sname]
        be_map = {}
        for rho in [0.8, 1.0, 1.25, 1.5]:
            row = []
            for f in [4, 6, 8, 10]:
                # Check feasibility at E_smt=1.0..2.0
                lo, hi = 1.0, min(2.0, 1.0 + min(rho, 1.0 / rho))
                # If upper bound infeasible or still loses, mark >hi
                def val(e):
                    rr = rates_from_esmt(e, rho)
                    if rr is None:
                        return 1e9
                    res = simulate(blocks_dq, pm, fm, "sibling_affine_elastic", f, 24, rr[0], rr[1], tiny_inline=True, two_lock_per_job=False)
                    return price_result(res, bs)["ratio"]
                # Find valid bracket
                valid_hi = hi
                while valid_hi > 1.0 and rates_from_esmt(valid_hi, rho) is None:
                    valid_hi -= 0.01
                if val(valid_hi) > 1.0:
                    be_map[f"rho{rho}_F{f}"] = None
                    row.append(f"F={f}:> {valid_hi:.2f}")
                elif val(1.0) <= 1.0:
                    be_map[f"rho{rho}_F{f}"] = 1.0
                    row.append(f"F={f}:<=1.00")
                else:
                    a, z = 1.0, valid_hi
                    for _ in range(18):
                        mid = 0.5 * (a + z)
                        if val(mid) <= 1.0:
                            z = mid
                        else:
                            a = mid
                    be_map[f"rho{rho}_F{f}"] = round(z, 3)
                    row.append(f"F={f}:{z:.3f}")
            if rho in (1.0, 1.25):
                print(f"  {sname:15s} rho={rho:4.2f}: " + "  ".join(row))
        summary["breakeven"][sname] = be_map

    # 6. Sensitivity to L3 spill & HITM & VMA pricing (B_central, sibling_affine_elastic F=6, W=24, E_smt=1.35)
    print("\n=== 6. PRICING SENSITIVITY (B_central, sib_aff, F=6, W=24, E_smt=1.35, base=125.7ms) ===")
    res_ref = simulate(blocks_dq, 775.0, 405.0, "sibling_affine_elastic", 6, 24, r_p, r_f, tiny_inline=True, two_lock_per_job=False)
    sens = []
    for label, kw in [
        ("zero_overhead (optimistic)", dict(sync_us_per_lock=0, hitm_us_per_mib=0, l3_spill_ms_per_mib=0, vma_ms_per_writer=0)),
        ("low_overhead", dict(sync_us_per_lock=0.2, hitm_us_per_mib=60, l3_spill_ms_per_mib=0.4, vma_ms_per_writer=0.15)),
        ("default_priced", dict(sync_us_per_lock=0.4, hitm_us_per_mib=120, l3_spill_ms_per_mib=0.8, vma_ms_per_writer=0.35)),
        ("heavy_l3_dram (2x)", dict(sync_us_per_lock=0.6, hitm_us_per_mib=240, l3_spill_ms_per_mib=1.6, vma_ms_per_writer=0.70)),
        ("severe_l3_dram (4x)", dict(sync_us_per_lock=0.8, hitm_us_per_mib=360, l3_spill_ms_per_mib=3.2, vma_ms_per_writer=1.00)),
    ]:
        pr = price_result(res_ref, b, **kw)
        sens.append({"label": label, **pr})
        print(f"  {label:28s}: {pr['priced_wall_ms']:6.2f}ms ({pr['ratio']:.3f}x) | gain={pr['gain_ms']:+6.2f}ms | tax={pr['tax_ms']:+5.2f} (sync={pr['sync_ms']:+.2f} hitm={pr['hitm_ms']:+.2f} l3={pr['l3_spill_ms']:+.2f} vma={pr['vma_ms']:+.2f})")
    summary["sensitivity"] = sens

    # 7. De-quantized vs raw min4 sensitivity check
    print("\n=== 7. DE-QUANTIZED (CV 0.25) vs RAW MIN4 (CV 0.56) CHECK (B_central, sib_aff, F=6, E_smt=1.35) ===")
    for w in [16, 24, 40]:
        rd = simulate(blocks_dq, 775.0, 405.0, "sibling_affine_elastic", 6, w, r_p, r_f, tiny_inline=True, two_lock_per_job=False)
        rr = simulate(blocks_raw, 775.0, 405.0, "sibling_affine_elastic", 6, w, r_p, r_f, tiny_inline=True, two_lock_per_job=False)
        br = simulate(blocks_raw, 775.0, 405.0, "base_homo10", 0, 40, 1.0, 1.0, tiny_inline=False, two_lock_per_job=True)
        pd = price_result(rd, b)
        pr = price_result(rr, br)
        print(f"  W={w:2d}: dq={pd['priced_wall_ms']:6.2f}ms ({pd['ratio']:.3f}x, st={rd.window_stalls:3d}, tail={rd.tail_drain_ms:.2f}) | raw={pr['priced_wall_ms']:6.2f}ms ({pr['ratio']:.3f}x, st={rr.window_stalls:3d}, tail={rr.tail_drain_ms:.2f})")

    # 8. Backpressure defect demo: index_peel (broken under peel_all) vs live_buf vs byte_cap=6.0 MiB
    print("\n=== 8. BACKPRESSURE COMPARISON (A_finish_heavy 675P/505F, sib_aff, W=24, E_smt=1.35) ===")
    ba = base_dq["A_finish_heavy"]
    bp_out = []
    for f in [2, 4, 6]:
        for label, bp, bcap in [
            ("index_peel (BROKEN)", "index_peel", 0.0),
            ("live_buf (FIXED)", "live_buf", 0.0),
            ("live_buf+cap6MiB", "live_buf", 6.0),
        ]:
            rx = simulate(blocks_dq, 675.0, 505.0, "sibling_affine_elastic", f, 24, r_p, r_f, True, False, bp, bcap)
            px = price_result(rx, ba)
            bp_out.append({"f": f, "mode": label, **px, "avg_live_mib": round(rx.avg_live_mib, 2), "peak_live_mib": round(rx.peak_live_mib, 2), "max_ready_q": rx.max_ready_q, "peak_bufs": rx.peak_live_bufs})
            print(f"  F={f} {label:22s}: wall={px['priced_wall_ms']:6.2f}ms (raw={px['raw_wall_ms']:6.2f}, l3={px['l3_spill_ms']:+6.2f}) | avgB={rx.avg_live_mib:6.2f} peakB={rx.peak_live_mib:6.2f}MiB maxRQ={rx.max_ready_q:3d} pkBuf={rx.peak_live_bufs:3d}")
    summary["backpressure_cmp"] = bp_out

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with open(out_path, "w") as f:
        json.dump(summary, f, indent=2)
    print(f"\nSaved {out_path}")


if __name__ == "__main__":
    main()
