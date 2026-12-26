#!/usr/bin/env python3
"""Exact discrete-event replay of src/placed/contiguous.rs Pool::take/worker state machine.

Models 10 workers on the exact per-block sequence (wikidata-x4, wikidata x1, and stress cases).
Reports:
- simulated makespan (ms) and idle% (utilization loss from head-of-line window blocking & tail)
- peak_pending_total, peak_pending_open, peak_live_open_buffers
- estimated peak_pending_live_MB and peak_pending_cap_MB (calibrated to v0.5.38 census:
  Open live ~271 KiB [Program+pre] / Open cap ~950 KiB; runt live ~0.5 KiB)
- cross-worker Plan->Finish handoff % (p2f_diff)
- lock ops and notify_all wakeup counts (vs targeted single-waiter wakeups)

Stage cost calibration (i9-10900K, v0.5.38, wikidata-x4 = 1209 ms api_cpu across 1,724 blocks):
  plan_cpu = magic_scan excluded (~24 ms pre-epoch); remaining ~1,185 ms split using
  stage-counters-i9 proportions adjusted for v0.5.38:
    plan_share   ≈ 0.65 (huffman + mtf/front-ranks + pass1 + induction + wiring + chase)
    finish_share ≈ 0.35 (Program::emit spelling + tile CRC + fresh-page clear_page/faults)
  We also run sensitivity at finish_share = 0.25 and 0.45.
"""

import heapq
import pathlib
import sys


def load_blocks(tsv: pathlib.Path) -> list[dict]:
    lines = tsv.read_text().splitlines()
    hdr = lines[0].split("\t")
    rows = []
    for line in lines[1:]:
        if not line.strip():
            continue
        d = dict(zip(hdr, line.split("\t")))
        rows.append(
            {
                "idx": int(d["idx"]),
                "span": int(d["span_bytes"]),
                "is_open": int(d["is_open"]) == 1,
                "syms": int(d["syms_bytes"]),
                "n_rows": int(d["n_rows"]),
                "m": int(d["m_ranks"]),
                "ns": int(d["ns_strips"]),
                "out": int(d["out_bytes"]),
                "alloc_q": int(d["alloc_bytes"]),
            }
        )
    return rows


def assign_costs(blocks: list[dict], finish_share: float = 0.35, total_ms: float = 1185.0) -> None:
    """Assign deterministic per-block plan_ms and finish_ms summing to total_ms (for x4)."""
    # Plan work scales with syms + m + ns + 0.5*n_rows (calibrated proxy)
    p_raw = []
    f_raw = []
    for b in blocks:
        if b["is_open"]:
            pw = 1.6 * b["syms"] + 2.2 * b["m"] + 3.0 * b["ns"] + 0.3 * b["n_rows"]
            fw = 1.0 * b["out"] + 2.0 * b["m"]
        else:
            # Tiny non-Open block: header + tiny huffman + mtf + tiny copy
            pw = max(1500.0, 2.0 * b["syms"] + 4.0 * b["n_rows"])
            fw = max(500.0, 1.5 * b["out"])
        p_raw.append(pw)
        f_raw.append(fw)
    # Normalize against wikidata-x4 scale (caller passes single-copy or x4)
    scale = (len(blocks) / 1724.0) * total_ms
    sp = sum(p_raw)
    sf = sum(f_raw)
    p_tot = scale * (1.0 - finish_share)
    f_tot = scale * finish_share
    for b, pw, fw in zip(blocks, p_raw, f_raw):
        b["plan_ms"] = p_tot * (pw / sp)
        b["finish_ms"] = f_tot * (fw / sf)


def simulate(
    blocks: list[dict],
    workers: int = 10,
    window: int = 40,
    runt_exempt: bool = False,
    max_open_in_flight: int | None = None,
    pending_byte_cap: int | None = None,
) -> dict:
    """Discrete-event simulation of Pool::take() with exact worker scheduling."""
    n = len(blocks)
    # State
    next_i = 0
    front = 0
    pending: dict[int, tuple[int, int]] = {}  # i -> (planner_worker, live_bytes)
    in_flight_plan: dict[int, int] = {}  # i -> worker
    free_open = 0
    live_open = 0
    peak_live_open = 0
    peak_pending_total = 0
    peak_pending_open = 0
    peak_pending_live_b = 0
    cur_pending_live_b = 0
    cur_pending_open = 0
    cur_in_flight_open = 0

    idle_workers: set[int] = set(range(workers))
    ev: list[tuple[float, int, str, int]] = []  # (time, worker, kind, block_idx)
    busy_time = 0.0
    p2f_diff = 0
    p2f_total = 0
    notify_all_calls = 0
    woken_total = 0
    lock_ops = 0
    t = 0.0

    # Approximate live Buffer bytes (from ten-worker-memory-traffic census on v0.5.38)
    def buf_live(b: dict) -> int:
        if b["is_open"]:
            return int(b["m"] * 2 + 65_000)  # ~271 KiB avg (page tape + Program)
        return min(b["out"], 2048) + 128

    def can_take_plan(i: int) -> bool:
        if i >= n:
            return False
        if not runt_exempt:
            if i - front >= window:
                return False
        else:
            # Tiny non-Open blocks (heuristic known pre-decode from span < 4096 B) do not take
            # an Open window slot; Open-sized candidates are bounded by max_open_in_flight.
            is_big_guess = blocks[i]["span"] >= 4096 or blocks[i]["is_open"]
            if is_big_guess and max_open_in_flight is not None and cur_in_flight_open >= max_open_in_flight:
                return False
            # Hard safety cap to avoid unbounded runts in pathological all-tiny streams
            if i - front >= 128:
                return False
        if pending_byte_cap is not None and i > front and cur_pending_live_b >= pending_byte_cap:
            return False
        return True

    def dispatch(now: float) -> None:
        nonlocal next_i, front, free_open, live_open, peak_live_open
        nonlocal peak_pending_total, peak_pending_open, peak_pending_live_b
        nonlocal cur_pending_live_b, cur_pending_open, cur_in_flight_open
        nonlocal p2f_diff, p2f_total, notify_all_calls, woken_total, lock_ops
        while idle_workers:
            w = min(idle_workers)
            # Ready finish takes precedence
            if front in pending:
                planner, lb = pending.pop(front)
                cur_pending_live_b -= lb
                if blocks[front]["is_open"]:
                    cur_pending_open -= 1
                idle_workers.remove(w)
                lock_ops += 1
                notify_all_calls += 1
                woken_total += len(idle_workers)
                p2f_total += 1
                if planner != w:
                    p2f_diff += 1
                dur = blocks[front]["finish_ms"]
                heapq.heappush(ev, (now + dur, w, "finish", front))
                front += 1
                continue
            if can_take_plan(next_i):
                i = next_i
                next_i += 1
                idle_workers.remove(w)
                lock_ops += 1
                is_big = (blocks[i]["span"] >= 4096 or blocks[i]["is_open"]) if runt_exempt else True
                if is_big:
                    if free_open > 0:
                        free_open -= 1
                    else:
                        live_open += 1
                        peak_live_open = max(peak_live_open, live_open)
                    cur_in_flight_open += 1
                in_flight_plan[i] = w
                dur = blocks[i]["plan_ms"]
                heapq.heappush(ev, (now + dur, w, "plan", i))
                continue
            break

    dispatch(0.0)
    while ev:
        now, w, kind, i = heapq.heappop(ev)
        t = now
        lock_ops += 1
        if kind == "plan":
            busy_time += blocks[i]["plan_ms"]
            in_flight_plan.pop(i)
            lb = buf_live(blocks[i])
            pending[i] = (w, lb)
            cur_pending_live_b += lb
            if blocks[i]["is_open"]:
                cur_pending_open += 1
            peak_pending_total = max(peak_pending_total, len(pending))
            peak_pending_open = max(peak_pending_open, cur_pending_open)
            peak_pending_live_b = max(peak_pending_live_b, cur_pending_live_b)
            if i == front:
                notify_all_calls += 1
                woken_total += len(idle_workers)
        else:
            busy_time += blocks[i]["finish_ms"]
            is_big = (blocks[i]["span"] >= 4096 or blocks[i]["is_open"]) if runt_exempt else True
            if is_big:
                free_open += 1
                cur_in_flight_open -= 1
        idle_workers.add(w)
        dispatch(now)

    assert front == n, f"incomplete: {front}/{n}"
    total_worker_time = t * workers
    idle_pct = 100.0 * (1.0 - busy_time / total_worker_time) if total_worker_time > 0 else 0.0
    return {
        "makespan": t,
        "idle_pct": idle_pct,
        "peak_pend": peak_pending_total,
        "peak_pend_open": peak_pending_open,
        "peak_live_open": peak_live_open,
        "peak_pend_mb": peak_pending_live_b / 1e6,
        # Calibrated cap from ten-worker-memory-traffic: 950 KiB/open buffer (post-A2 would be ~450 KiB)
        "peak_cap_mb": peak_live_open * 0.955,
        "p2f_pct": 100.0 * p2f_diff / max(1, p2f_total),
        "notify_all": notify_all_calls,
        "wasted_wakes": woken_total,
        "lock_ops": lock_ops,
    }


def make_stress(base_x1: list[dict]) -> dict[str, list[dict]]:
    x4 = [dict(b) for _ in range(4) for b in base_x1]
    opens = [dict(b) for b in x4 if b["is_open"]]
    runts = [dict(b) for b in x4 if not b["is_open"]]
    # Stress A: 20 heaviest Open blocks first (front-loaded stall)
    opens_desc = sorted(opens, key=lambda b: b["plan_ms"], reverse=True)
    front_heavy = opens_desc[:20] + [dict(b) for b in x4]
    # Stress B: alternating heaviest / lightest Open blocks with interleaved runts
    opens_asc = list(reversed(opens_desc))
    alt = []
    for i in range(len(opens_desc) // 2):
        alt.append(opens_desc[i])
        alt.append(opens_asc[i])
        if i < len(runts):
            alt.append(runts[i])
    # Stress C: runt-storm (5 tiny blocks between every Open block)
    storm = []
    ri = 0
    for b in opens[:200]:
        storm.append(b)
        for _ in range(5):
            storm.append(dict(runts[ri % len(runts)]))
            ri += 1
    return {
        "wikidata-x4": x4,
        "wikidata-x1": [dict(b) for b in base_x1],
        "stress-front-heavy": front_heavy,
        "stress-alt-hetero": alt,
        "stress-runt-storm": storm,
    }


def main() -> None:
    tsv = pathlib.Path(sys.argv[1])
    base = load_blocks(tsv)
    # Calibrate x1 -> x4 total = 1185 ms
    x4_tmp = [dict(b) for _ in range(4) for b in base]
    assign_costs(x4_tmp, finish_share=0.35, total_ms=1185.0)
    # Copy calibrated costs back to base
    for i in range(len(base)):
        base[i]["plan_ms"] = x4_tmp[i]["plan_ms"]
        base[i]["finish_ms"] = x4_tmp[i]["finish_ms"]

    cases = make_stress(base)
    configs = [
        ("base W=40", dict(window=40)),
        ("W=32", dict(window=32)),
        ("W=24", dict(window=24)),
        ("W=20", dict(window=20)),
        ("W=16", dict(window=16)),
        ("W=12", dict(window=12)),
        ("W=10", dict(window=10)),
        ("runt-ex O=20", dict(runt_exempt=True, max_open_in_flight=20)),
        ("runt-ex O=16", dict(runt_exempt=True, max_open_in_flight=16)),
        ("runt-ex O=14", dict(runt_exempt=True, max_open_in_flight=14)),
        ("runt-ex O=12", dict(runt_exempt=True, max_open_in_flight=12)),
        ("runt-ex O=10", dict(runt_exempt=True, max_open_in_flight=10)),
        ("byte<=4MB", dict(window=40, pending_byte_cap=4_000_000)),
        ("byte<=2MB", dict(window=40, pending_byte_cap=2_000_000)),
        ("rx+byte<=2MB", dict(runt_exempt=True, max_open_in_flight=20, pending_byte_cap=2_000_000)),
    ]

    for cname, blks in cases.items():
        print(f"\n=== {cname} ({len(blks)} blocks) ===")
        print(
            f"{'config':14s} {'ms':>7s} {'idle%':>6s} {'pPend':>5s} {'pOpen':>5s} "
            f"{'liveO':>5s} {'pendMB':>7s} {'capMB':>6s} {'p2f%':>5s} {'nAll':>5s} {'wakes':>6s}"
        )
        for label, kw in configs:
            r = simulate(blks, **kw)
            print(
                f"{label:14s} {r['makespan']:7.2f} {r['idle_pct']:5.2f}% {r['peak_pend']:5d} "
                f"{r['peak_pend_open']:5d} {r['peak_live_open']:5d} {r['peak_pend_mb']:6.2f} "
                f"{r['peak_cap_mb']:6.2f} {r['p2f_pct']:4.1f}% {r['notify_all']:5d} {r['wasted_wakes']:6d}"
            )

    # Sensitivity sweep on wikidata-x4 across finish_share
    print("\n=== Sensitivity: finish_share (wikidata-x4) ===")
    for fs in (0.25, 0.35, 0.45):
        b_copy = [dict(b) for b in base]
        x4_s = [dict(b) for _ in range(4) for b in b_copy]
        assign_costs(x4_s, finish_share=fs, total_ms=1185.0)
        for label, kw in [
            ("base W=40", dict(window=40)),
            ("runt-ex O=16", dict(runt_exempt=True, max_open_in_flight=16)),
            ("runt-ex O=12", dict(runt_exempt=True, max_open_in_flight=12)),
            ("byte<=2MB", dict(window=40, pending_byte_cap=2_000_000)),
        ]:
            r = simulate(x4_s, **kw)
            print(f"  fs={fs:.2f} {label:14s}: ms={r['makespan']:6.2f} idle={r['idle_pct']:5.2f}% liveO={r['peak_live_open']:2d} pendMB={r['peak_pend_mb']:5.2f}")


if __name__ == "__main__":
    main()
