"""Scorer tests for the contention-competitor injection test (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
BLOCKS = 36
ROUNDS = 12
CELLS = ph.cells(ph.PASSES)
PROV = {
    "rounds": ROUNDS,
    "threads": 10,
    "reference": {"sha256": HASH, "out": ph.DECODED_BYTES},
    "cells": list(CELLS),
    "passes": list(ph.PASSES),
}
# extra invert DRAM-stall cycles each arm adds over window 9 (summed over workers)
EXTRA = {ph.POOLW9: 0.0, ph.CAP: 0.0, ph.READ: 0.0, ph.WRITE: 0.0, ph.POOL9: 400e6}


def window(values, ns=1_000_000, windows=1):
    return {"values": [int(v) for v in values], "enabled": int(ns), "running": int(ns), "windows": windows, "mux": 0}


def worker_parts(p, extra, k, r, pf_scale=1.0, l2_scale=1.0):
    jit = 1 + (r % 3) * 0.001
    base = 50e6 * k / 4 * jit
    stall = base * 0.05 + extra
    if p == "H1":
        inv = [base + extra, base * 2, base * 0.5 + extra, base * 0.2 + extra, stall]
    elif p == "H2":
        inv = [base, base * 2, 1e5 * k, 2e5 * k * l2_scale, 1e5 * k]
    else:
        inv = [base, base * 2, 2.5e5 * k * l2_scale, 3e5 * k * pf_scale, 3e3 * k + extra / 1e3]
    small = [base / 4, base / 2, 1000, 1000, 10]
    return {
        "other": window([1000] * 5, windows=k),
        "read": window(small, windows=k),
        "front": window(small, windows=k),
        "invert": window(inv, ns=base / 4, windows=k),
        "finish": window(small, windows=k),
    }


def child(arm, p, r, extra=None, pf=None, l2=None, rate=1.0, aggr_llc=0.0):
    extra = EXTRA if extra is None else extra
    n = ph.workers_of(arm, 10)
    per = [BLOCKS // n + (i < BLOCKS % n) for i in range(n)]
    threads = []
    for i, k in enumerate(per):
        threads.append({"name": f"pool-{i}", "marks": 3 * k, "span_ns": 1,
                        "parts": worker_parts(p, extra[arm] / n, k, r, (pf or {}).get(arm, 1.0), (l2 or {}).get(arm, 1.0))})
    zero = window([0] * 5, ns=0, windows=0)
    threads.append({"name": "main", "marks": 2, "span_ns": 1,
                    "parts": {"other": window([1000] * 5), "read": zero, "front": zero, "invert": zero, "finish": zero}})
    ag = None
    if arm in ph.AGGRESSOR_ARMS:
        cls = ph.AGGRESSOR_ARMS[arm]
        size, bps = ph.DOSE[cls]
        done = [int(bps * 0.15 * rate)] * 3
        for k in range(3):
            threads.append({"name": f"aggr-{k}", "marks": 2, "span_ns": 1,
                            "parts": {"other": window([1e6, 1e6, aggr_llc * done[k] / 64 if p == "H2" else 0, 0, 0]),
                                      "read": zero, "front": zero, "invert": zero, "finish": zero}})
        ag = {"class": cls, "threads": 3, "bytes_per_thread": size, "rate_bps": bps,
              "done_bytes": done, "ns": [150_000_000] * 3}
    events = ph.EVENTS[p]
    return {
        "arm": arm, "factors": "C", "termination": "success", "hash": HASH, "out": ph.DECODED_BYTES,
        "wall": 0.15 if arm != ph.POOL9 else 0.10, "threads": 9, "window": 0, "lazy": False,
        "service": False, "pipelined": False, "blocks": BLOCKS,
        "crossing": {"walk": "codes", "missing": 0, "bad": 0, "record_refused": 0, "supplied": 20},
        "c_record": {"walk_lanes": 20},
        "c_timed": {"replay_lanes": 20, "constructed": 0, "replay_fallback": 0, "replay_edge_copy_bytes": 0},
        "timed_path": f"pool({n} workers + delivering thread)", "pool_window": ph.window_of(arm, n),
        "candidates": BLOCKS, "traced": False, "per_pass": False, "copied_bytes": 0,
        "parts": {"pass": p, "events": list(events), "threads": threads, "errors": []},
        "aggressor": ag,
    }


def rows(mutate=None, **kw):
    out = []
    for r in range(ROUNDS):
        for c in CELLS:
            a, p = ph.split(c)
            row = {"round": r, "cell": c, "arm": a, "pass": p, "rc": 0, "timed_out": False,
                   "temp_c_before": 40.0, "imc": None, "imc_idle": None, "child": child(a, p, r, **kw)}
            if mutate:
                mutate(row)
            out.append(row)
    return out


def test_cells_and_window():
    assert len(CELLS) == 15
    assert ph.window_of(ph.CAP, 9) == 9 and ph.window_of(ph.POOL9, 9) == 36


def test_one_class_reproduces():
    extra = dict(EXTRA, **{ph.WRITE: 300e6, ph.READ: 100e6})
    res = ph.score(rows(extra=extra), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: COMPETITOR: OUTPUT-STREAM"), res["outcome"]
    cls = res["summary"]["classes"]
    assert cls["write"]["outcome"] == "REPRODUCES"
    assert cls["read"]["outcome"] == "PARTIAL"
    assert cls["cap"]["outcome"] == "NO-EFFECT"


def test_unreproduced():
    res = ph.score(rows(), PROV, smoke=False)
    assert "UNREPRODUCED" in res["outcome"], res["outcome"]


def test_gap_not_reproduced():
    res = ph.score(rows(extra=dict(EXTRA, **{ph.POOL9: 0.0})), PROV, smoke=False)
    assert "GAP-NOT-REPRODUCED" in res["outcome"]


def test_flags_keep_a_class_from_being_named():
    extra = dict(EXTRA, **{ph.CAP: 300e6})
    res = ph.score(rows(extra=extra, l2={ph.CAP: 1.2}, aggr_llc=0.5), PROV, smoke=False)
    v = res["summary"]["classes"]["cap"]
    assert v["outcome"] == "REPRODUCES"
    assert "L2-POLLUTED" in v["flags"] and "NOT-RESIDENT" in v["flags"]
    assert res["outcome"].startswith("VALID: COMPETITOR-FLAGGED: CAPACITY"), res["outcome"]


def test_dose_short_and_prefetch_lost():
    extra = dict(EXTRA, **{ph.READ: 300e6})
    res = ph.score(rows(extra=extra, rate=0.8, pf={ph.READ: 0.8, ph.POOL9: 0.78}), PROV, smoke=False)
    v = res["summary"]["classes"]["read"]
    assert "DOSE-SHORT" in v["flags"]
    assert v.get("prefetch") == "PREFETCH-LOST"


def test_void_on_missing_aggressor():
    def drop(row):
        if row["arm"] == ph.CAP and row["round"] == 3:
            row["child"]["parts"]["threads"] = [t for t in row["child"]["parts"]["threads"] if t["name"] != "aggr-2"]
    res = ph.score(rows(mutate=drop), PROV, smoke=False)
    assert res["outcome"].startswith("VOID") and "aggressor threads" in res["outcome"]


def test_void_on_wrong_dose_or_stray_aggressor():
    def wrong(row):
        if row["arm"] == ph.READ and row["round"] == 0:
            row["child"]["aggressor"]["rate_bps"] = 1.0
        if row["arm"] == ph.POOLW9 and row["round"] == 1:
            row["child"]["aggressor"] = copy.deepcopy({"class": "cap"})
    res = ph.score(rows(mutate=wrong), PROV, smoke=False)
    assert "aggressor record" in " ".join(res["problems"])
    assert "aggressors in an arm without them" in " ".join(res["problems"])
