"""Scorer tests for the per-thread core-counter attribution (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
BLOCKS = 40
ROUNDS = 12
CELLS = ph.cells(ph.PASSES)
PROV = {
    "rounds": ROUNDS,
    "threads": 10,
    "reference": {"sha256": HASH, "out": ph.DECODED_BYTES},
    "cells": list(CELLS),
    "passes": list(ph.PASSES),
}


def window(values, ns=1_000_000, windows=1):
    return {"values": list(values), "enabled": ns, "running": ns, "windows": windows, "mux": 0}


def zero(n):
    return window([0] * n, ns=0, windows=0)


def counts(p, cycles, l3, l2, total, instr):
    """One part's counts for pass `p`: H1 from its stall components; H2 and H3 scaled from cycles."""
    if p == "H1":
        return [cycles, instr, total, l2, l3]
    if p == "H2":
        return [cycles, instr, l3 // 100, l2 // 50, l3 // 400]
    return [cycles, instr, l2 // 60, l2 // 200, l3 // 120]


def parts_report(arm, p, extra_l3, r):
    """Per-thread parts: decoding threads split their blocks; the pool's workers read, the
    stream's scanner reads. `extra_l3` adds DRAM-stall cycles to the pool's invert part."""
    pooled = arm in ph.POOLED
    n = ph.workers_of(arm, 10) if pooled else 8
    names = [f"pool-{i}" for i in range(n)] if pooled else [f"mibz2-{i}" for i in range(n)]
    threads = []
    per = [BLOCKS // n + (i < BLOCKS % n) for i in range(n)]
    jitter = 1 + (r % 3) * 0.001
    for name, k in zip(names, per):
        base_c = int(60e6 / n * k / (BLOCKS / n) * jitter)
        inv_l3 = int(base_c * 0.2) + (int(extra_l3 / n) if arm == ph.POOL9 else 0)
        inv = counts(p, base_c + (int(extra_l3 / n) if arm == ph.POOL9 else 0), inv_l3, int(base_c * 0.3) + (int(extra_l3 / n) if arm == ph.POOL9 else 0), int(base_c * 0.5) + (int(extra_l3 / n) if arm == ph.POOL9 else 0), base_c * 2)
        front = counts(p, base_c // 4, base_c // 40, base_c // 20, base_c // 8, base_c // 2)
        fin = counts(p, base_c // 5, base_c // 50, base_c // 25, base_c // 10, base_c // 3)
        threads.append({
            "name": name, "marks": 3 * k, "span_ns": 1,
            "parts": {
                "other": window([1000] * 5, windows=k),
                "read": window(counts(p, base_c // 3, 1000, 2000, 5000, base_c), windows=k) if pooled else zero(5),
                "front": window(front, windows=k),
                "invert": window(inv, windows=k),
                "finish": window(fin, windows=k),
            },
        })
    if not pooled:
        threads.append({"name": "mibz2-scan", "marks": 2 * BLOCKS, "span_ns": 1, "parts": {
            "other": window([1000] * 5), "read": window(counts(p, 20e6, 1000, 2000, 5000, 40e6), windows=BLOCKS),
            "front": zero(5), "invert": zero(5), "finish": zero(5)}})
    threads.append({"name": "main", "marks": 1, "span_ns": 1, "parts": {
        "other": window([5000] * 5), "read": zero(5), "front": zero(5), "invert": zero(5), "finish": zero(5)}})
    return {"pass": p, "events": list(ph.EVENTS[p]), "modes": "user+kernel", "threads": threads, "errors": []}


def child(arm, p, r, wall, extra_l3=20e6):
    pooled = arm in ph.POOLED
    w = ph.workers_of(arm, 10)
    return {
        "arm": arm, "factors": "C",
        "crossing": {"walk": "codes", "record_traced": 9, "record_refused": 0, "store_bytes": 1, "supplied": 9,
                     "missing": 0, "bad": 0, "grown_bytes": 0, "grow_ns": 0},
        "threads": 8, "window": 32, "lazy": True, "service": False, "pipelined": False,
        "blocks": BLOCKS, "wall": wall, "out": ph.DECODED_BYTES, "hash": HASH,
        "c_record": {"admitted": 9, "refused": 0, "walk_lanes": 9, "walk_fallback": 0},
        "c_timed": {"constructed": 0, "replay_lanes": 9, "replay_fallback": 0, "replay_edge_copy_bytes": 0},
        "copied_bytes": 0, "per_pass": False, "traced": False,
        "timed_path": f"pool({w} workers + delivering thread)" if pooled else "stream",
        "pool_window": ph.window_of(arm, w) if pooled else 0, "candidates": BLOCKS if pooled else 0,
        "parts": parts_report(arm, p, extra_l3, r) if p else None,
        "termination": "success",
    }


def rows(extra_l3=20e6, mutate=None):
    out = []
    for r in range(ROUNDS):
        for pos, c in enumerate(CELLS):
            a, p = ph.split(c)
            wall = {"PCa0nL": 0.100, "PW9Ca0nL": 0.1005, "Ca0nL": 0.112}[a] * (1 + 0.001 * ((r * 7 + pos) % 5))
            if p:
                wall *= 1.004
            row = {"round": r, "position": pos, "cell": c, "arm": a, "pass": p, "temp_c_before": 50.0,
                   "rc": 0, "timed_out": False, "user_s": 1, "sys_s": 0, "maxrss_kib": 1,
                   "imc": None, "clock": None, "imc_idle": None,
                   "child": child(a, p, r, wall, extra_l3)}
            if mutate:
                mutate(row)
            out.append(row)
    return out


def test_matched_when_concurrency_agrees():
    def stretch(row):
        # the stream's decoding threads on-CPU as long as window 9's, a block for a block
        if row["arm"] == "Ca0nL" and row["pass"]:
            for t in row["child"]["parts"]["threads"]:
                if t["name"].startswith("mibz2-") and t["name"] != "mibz2-scan":
                    for part in ph.DECODE_PARTS:
                        t["parts"][part]["enabled"] = t["parts"][part]["running"] = int(1_000_000 * 9 / 8 * 0.112 / 0.1005)
    res = ph.score(rows(mutate=stretch), PROV, smoke=False)
    m = res["summary"]["verdicts"]["matched"]
    assert m["concurrency_matched"], m["active_decoders"]
    assert m["outcome"] == "GAP-NOT-REPRODUCED", m


def test_window_of():
    assert ph.window_of("PW9Ca0nL", 9) == 9 and ph.window_of("PCa0nL", 9) == 36


def test_cells_and_names():
    assert len(CELLS) == 12
    assert ph.split("PCa0nL:H1") == ("PCa0nL", "H1")
    assert ph.split("Ca0nL") == ("Ca0nL", "")
    assert ph.decoding("pool-3", "PCa0nL") and not ph.decoding("main", "PCa0nL")
    assert ph.decoding("mibz2-7", "Ca0nL") and not ph.decoding("mibz2-scan", "Ca0nL")
    assert ph.role("mibz2-scan", "Ca0nL") == "scanner"


def test_dram_stall_dominates():
    res = ph.score(rows(), PROV, smoke=False)
    assert res["outcome"].startswith("VALID"), res["outcome"]
    assert res["summary"]["verdicts"]["context"]["outcome"] == "DRAM-STALL-DOMINATES"
    m = res["summary"]["verdicts"]["matched"]
    assert m["outcome"].startswith("CONCURRENCY-UNMATCHED") and "GAP-NOT-REPRODUCED" in m["outcome"], m
    v = res["summary"]["verdicts"]["contention"]
    assert v["outcome"] == "DRAM-STALL-DOMINATES", v
    assert v["largest_part"] == "invert"
    comps = v["components"]
    assert abs(sum(c["share"] for c in comps.values()) - 1) < 1e-9
    assert not v["more_work"]
    t = res["summary"]["traffic"]["PCa0nL"]["llc_miss"]
    assert t["by_part"]["worker.invert"]["share"] > 0.5


def test_no_gap():
    res = ph.score(rows(extra_l3=0), PROV, smoke=False)
    # with no extra cycles the default window does window 9's work: no gap
    v = res["summary"]["verdicts"]["contention"]
    assert v["outcome"] == "GAP-NOT-REPRODUCED", v


def test_unscheduled_pass_is_unmeasured_not_void():
    def mux(row):
        if row["pass"] == "H1":
            for t in row["child"]["parts"]["threads"]:
                for w in t["parts"].values():
                    w["running"] = w["enabled"] // 2
    res = ph.score(rows(mutate=mux), PROV, smoke=False)
    assert res["outcome"].startswith("VALID")
    assert res["summary"]["verdicts"]["contention"]["outcome"] == "UNMEASURED"
    assert "H2" in res["summary"]["scheduled_share"]


def test_void_on_missing_invert_window():
    def drop(row):
        if row["cell"] == "PCa0nL:H2" and row["round"] == 3:
            row["child"]["parts"]["threads"][0]["parts"]["invert"]["windows"] -= 1
    res = ph.score(rows(mutate=drop), PROV, smoke=False)
    assert res["outcome"].startswith("VOID") and "invert windows" in res["outcome"]


def test_void_on_uncounted_cell_counting_and_errors():
    def bad(row):
        if row["cell"] == "Ca0nL" and row["round"] == 0:
            row["child"]["parts"] = copy.deepcopy(parts_report("Ca0nL", "H1", 0, 0))
        if row["cell"] == "Ca0nL:H3" and row["round"] == 1:
            row["child"]["parts"]["errors"] = ["perf_event_open: errno 13"]
    res = ph.score(rows(mutate=bad), PROV, smoke=False)
    assert "an uncounted cell counted" in " ".join(res["problems"])
    assert "counter errors" in " ".join(res["problems"])


def test_void_without_scanner():
    def noscan(row):
        if row["cell"] == "Ca0nL:H1" and row["round"] == 2:
            row["child"]["parts"]["threads"] = [t for t in row["child"]["parts"]["threads"] if t["name"] != "mibz2-scan"]
    res = ph.score(rows(mutate=noscan), PROV, smoke=False)
    assert "scanner did not count" in res["outcome"]


def test_void_on_temperature_spread():
    def hot(row):
        if row["cell"] == "PW9Ca0nL:H3":
            row["temp_c_before"] = 60.0
    res = ph.score(rows(mutate=hot), PROV, smoke=False)
    assert res["outcome"].startswith("VOID") and "temperature" in res["outcome"]


def test_more_work_flag():
    def more(row):
        c = row["child"]
        if row["arm"] == "PCa0nL" and row["pass"] == "H1":
            for t in c["parts"]["threads"]:
                for part in ph.DECODE_PARTS:
                    t["parts"][part]["values"][1] = int(t["parts"][part]["values"][1] * 1.2)
    res = ph.score(rows(mutate=more), PROV, smoke=False)
    assert res["summary"]["verdicts"]["contention"]["more_work"]
