"""Scorer tests for the pool-with-OSF against shipped comparison (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = {"x4": "a" * 64, "x1": "b" * 64}
BLOCKS = {"x4": 6896, "x1": 1724}
PROV = {
    "rounds": 12,
    "cells": [list(c) for c in ph.CELLS],
    "references": {k: {"sha256": HASH[k], "out": ph.DECODED_BYTES[k]} for k in HASH},
    "binaries": {"pin_features": ["default", "out-scratch-flat", "pooled-division"]},
}


def child(arm, corpus, threads, wall):
    out = ph.DECODED_BYTES[corpus]
    return {
        "termination": "success", "hash": HASH[corpus], "out": out, "wall": wall,
        "threads": threads, "window": 32, "lazy": True, "service": False, "pipelined": False,
        "blocks": BLOCKS[corpus], "candidates": BLOCKS[corpus] if arm in ph.POOLED else 0,
        "copied_bytes": out if arm in ph.COPY_OUT else 0,
        "timed_path": f"pool({threads - 1} workers + delivering thread)" if arm in ph.POOLED else "stream",
        "layout": "...", "build": ph.ARM_SPEC[arm][2],
    }


BASE = {"SH": 0.150, "SHL": 0.145, "PL": 0.125, "R24": 0.160}


def rows(walls=None, per_cell=None, rss=None):
    """`walls` per arm everywhere; `per_cell` {cell_key: {arm: wall}} overrides."""
    out = []
    for r in range(12):
        for pos, (corpus, threads) in enumerate(ph.CELLS):
            key = ph.cell_key((corpus, threads))
            for i, arm in enumerate(ph.ARMS):
                w = dict(BASE, **(walls or {}), **((per_cell or {}).get(key, {})))[arm]
                k = 1 + 0.002 * ((r * 7 + pos * 3 + i) % 5 - 2)
                out.append({
                    "round": r, "position": i, "cell": key, "corpus": corpus, "threads": threads,
                    "arm": arm, "temp_c_before": 60.0, "rc": 0, "timed_out": False,
                    "user_s": 1.0, "sys_s": 0.1,
                    "maxrss_kib": (rss or {}).get(arm, 1000),
                    "child": child(arm, corpus, threads, w * k),
                    "imc": None, "imc_idle": None, "clock": None,
                })
    return out


def route(rs):
    return ph.score(rs, PROV, smoke=False)["summary"].get("route")


def test_port_when_pool_clearly_faster_everywhere():
    res = ph.score(rows(), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: PORT;"), res["outcome"]
    assert all(c["verdict"] == "POOL-FASTER" for c in res["summary"]["cells"].values())


def test_no_port_when_primary_not_faster():
    assert route(rows({"PL": 0.150})) == "NO-PORT"


def test_small_gain_beyond_noise_is_port():
    # about 0.972 on every cell: a primary gain beyond noise needs no minimum effect (§2b)
    assert route(rows({"PL": 0.141})) == "PORT"


def test_thread_scoped_dispatch_when_another_x4_cell_slower():
    assert route(rows(per_cell={"x4/20T": {"PL": 0.160}})) == "PORT-WITH-DISPATCH(threads)"


def test_size_scoped_dispatch_when_only_x1_slower():
    assert route(rows(per_cell={"x1/10T": {"PL": 0.165}})) == "PORT-WITH-DISPATCH(size)"


def test_both_scopes():
    cells = {"x4/4T": {"PL": 0.160}, "x1/4T": {"PL": 0.165}}
    assert route(rows(per_cell=cells)) == "PORT-WITH-DISPATCH(threads,size)"


def test_rss_weigh_flag():
    assert route(rows(rss={"PL": 1200})) == "PORT+RSS-WEIGH"
    assert route(rows(rss={"PL": 1100})) == "PORT"


def test_unresolved_cell():
    rs = rows()
    for row in rs:
        if row["cell"] == "x4/4T" and row["arm"] in ("PL", "SHL"):
            row["child"]["wall"] = 0.150 * ((1.01 if row["round"] % 2 else 0.99) if row["arm"] == "PL" else 1)
    res = ph.score(rs, PROV, smoke=False)
    assert res["summary"]["cells"]["x4/4T"]["verdict"] == "POOL-UNRESOLVED", res["outcome"]


def test_void_on_pool_fallback_path_and_candidates():
    rs = rows()
    next(r for r in rs if r["arm"] == "PL")["child"]["timed_path"] = "stream"
    assert ph.score(rs, PROV, smoke=False)["outcome"].startswith("VOID")
    rs = rows()
    next(r for r in rs if r["arm"] == "PL")["child"]["candidates"] += 1
    assert "candidates" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_void_on_wrong_build_copy_hash_and_features():
    rs = rows()
    next(r for r in rs if r["arm"] == "R24")["child"]["build"] = "pin"
    assert "build" in ph.score(rs, PROV, smoke=False)["outcome"]
    rs = rows()
    next(r for r in rs if r["arm"] == "SH")["child"]["copied_bytes"] = 0
    assert "copied" in ph.score(rs, PROV, smoke=False)["outcome"]
    rs = rows()
    next(r for r in rs if r["arm"] == "SHL")["child"]["hash"] = "0" * 64
    assert "libbzip2" in ph.score(rs, PROV, smoke=False)["outcome"]
    prov = copy.deepcopy(PROV)
    prov["binaries"]["pin_features"] = ["default", "pooled-division"]
    assert "OSF" in ph.score(rows(), prov, smoke=False)["outcome"]


def test_void_on_plan_drift_block_count_incomplete_and_temperature():
    rs = rows()
    next(r for r in rs if r["arm"] == "SHL" and r["cell"] == "x4/10T")["child"]["window"] = 64
    assert "plan differs" in ph.score(rs, PROV, smoke=False)["outcome"]
    rs = rows()
    next(r for r in rs if r["arm"] == "SH" and r["corpus"] == "x1")["child"]["blocks"] += 1
    assert "block count" in ph.score(rs, PROV, smoke=False)["outcome"]
    assert "incomplete" in ph.score(rows()[:-1], PROV, smoke=False)["outcome"]
    rs = rows()
    for row in rs:
        if row["arm"] == "PL":
            row["temp_c_before"] = 70.0
    assert "temperature" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_interleaved_and_seeded():
    s = ph.schedule(12, ph.CELLS)
    for visits in s:
        assert sorted(visits) == sorted((c, a) for c in ph.CELLS for a in ph.ARMS)
    assert s == ph.schedule(12, ph.CELLS)
    assert len({tuple(v) for v in s}) > 1
