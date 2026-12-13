"""Scorer tests for the PSHL memory-relief comparison (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
CORPORA = {c: {"reference": {"sha256": HASH, "out": ph.DECODED_BYTES}} for c, _ in ph.CELLS}
PROV = {"rounds": 12, "cells": [list(c) for c in ph.CELLS], "corpora": CORPORA}
BLOCKS = 1724


def child(arm, threads, wall):
    w = ph.workers_of(threads)
    pooled = arm in ph.POOLED
    return {
        "termination": "success", "hash": HASH, "out": ph.DECODED_BYTES, "wall": wall,
        "build": ph.BUILD, "threads": 8, "window": 32, "lazy": True, "service": False,
        "pipelined": False, "blocks": BLOCKS, "copied_bytes": 0,
        "fallback": False if pooled else False,
        "pool_window": ph.WINDOW_MULT[arm] * w if pooled else 0,
        "ahead_scans": 0, "hwm_reset": True, "hwm_before_kib": 60_000, "timed_hwm_kib": 100_000,
        "timed_path": f"pool({w} workers + delivering thread)" if pooled else "stream",
        "layout": "...",
    }


def rows(walls, gb=None, rss=None):
    """Every cell, `walls[arm]` seconds (with a little round jitter), `gb[arm]` GB of DRAM"""
    gb = gb or {}
    rss = rss or {}
    out = []
    for r in range(12):
        for corpus, threads in ph.CELLS:
            for pos, a in enumerate(ph.ARMS):
                wall = walls[a] * (1 + 0.001 * ((r * 7 + pos) % 5 - 2))
                bytes_ = gb.get(a, 2.0) * 1e9
                out.append({
                    "round": r, "corpus": corpus, "threads": threads, "position": pos, "arm": a,
                    "temp_c_before": 50.0, "rc": 0, "timed_out": False,
                    "user_s": 1.2, "sys_s": 0.1,
                    "maxrss_kib": rss.get(a, 100_000) + r,
                    "imc": {e: {"bytes": bytes_ / 2, "unit": "B", "enabled_pct": 100.0} for e in ph.IMC_EVENTS},
                    "imc_idle": {"seconds": 0.25, "rate_bps": 0.0},
                    "clock": {"cycles": 4.9e9, "ref-cycles": 3.7e9},
                    "child": child(a, threads, wall) | {"timed_hwm_kib": rss.get(a, 100_000) + r},
                })
    return out


BASE = {"SHL": 0.157, "PSHL": 0.152, "PL4": 0.152, "PW2": 0.151, "PI4": 0.149, "PI2": 0.148}


def test_relief_faster():
    res = ph.score(rows(BASE, gb={"PI2": 1.5}, rss={"PI2": 90_000}), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: x4@10 RELIEF-FASTER"), res["outcome"]
    assert res["summary"]["verdict"]["origin"] == "REPRODUCES"
    assert "GUARDS-PASS" in res["outcome"]


def test_relief_noninferior_and_trade():
    walls = dict(BASE, PI2=0.1525)
    res = ph.score(rows(walls, gb={"PI2": 1.5}), PROV, smoke=False)
    assert " RELIEF;" in res["outcome"], res["outcome"]
    walls = dict(BASE, PI2=0.1545)
    res = ph.score(rows(walls, gb={"PI2": 1.5}), PROV, smoke=False)
    assert "SLOWER" in res["outcome"], res["outcome"]


def test_no_relief():
    walls = dict(BASE, PI2=0.152)
    res = ph.score(rows(walls), PROV, smoke=False)
    assert "NO-RELIEF" in res["outcome"], res["outcome"]


def test_guard_fail():
    walls = dict(BASE, PI2=0.16)
    r = rows(BASE, gb={"PI2": 1.5})
    for row in r:
        if row["corpus"] == "text" and row["arm"] == "PI2":
            row["child"]["wall"] = walls["PI2"] * 1.2
    res = ph.score(r, PROV, smoke=False)
    assert "GUARDS-FAIL" in res["outcome"], res["outcome"]


def test_void_on_fallback_window_and_hash():
    for mutate, needle in (
        (lambda c: c.update(fallback=True), "fell back"),
        (lambda c: c.update(pool_window=36), "window"),
        (lambda c: c.update(hash="0" * 64), "differs from libbzip2"),
        (lambda c: c.update(hwm_reset=False), "peak RSS was not isolated"),
    ):
        r = rows(BASE)
        target = next(x for x in r if x["arm"] == "PI2" and x["threads"] == 6)
        mutate(target["child"])
        res = ph.score(r, PROV, smoke=False)
        assert res["outcome"].startswith("VOID") and needle in res["outcome"], res["outcome"]


def test_void_on_incomplete_grid_and_temperature():
    r = rows(BASE)[:-1]
    assert ph.score(r, PROV, smoke=False)["outcome"].startswith("VOID: incomplete grid")
    r = rows(BASE)
    for row in r:
        if row["arm"] == "PI2":
            row["temp_c_before"] = 60.0
    assert "temperature" in ph.score(r, PROV, smoke=False)["outcome"]


def test_schedule_complete_and_seeded():
    s = ph.schedule(12, ph.CELLS)
    assert len(s) == 12 * len(ph.CELLS)
    assert all(sorted(arms) == sorted(ph.ARMS) for *_, arms in s)
    assert s == ph.schedule(12, ph.CELLS)
    assert copy.deepcopy(s)[0][1:3] == ("x4", 10)
