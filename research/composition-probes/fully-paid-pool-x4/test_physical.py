"""Scorer tests for the fully paid pool comparison (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}
BLOCKS = 1724


def child(arm, wall):
    binary, _, build = ph.ARM_SPEC[arm]
    c = {
        "termination": "success", "hash": HASH, "out": ph.DECODED_BYTES, "wall": wall,
        "threads": 8, "window": 32, "lazy": True, "service": False, "pipelined": False,
        "blocks": BLOCKS, "candidates": BLOCKS if arm in ph.POOLED else 0,
        "copied_bytes": ph.DECODED_BYTES if arm in ph.COPY_OUT else 0,
        "timed_path": "pool(9 workers + delivering thread)" if arm in ph.POOLED else "stream",
        "layout": "...",
    }
    if binary == "oracle":
        c |= {
            "crossing": {"walk": "codes", "record_refused": 0, "supplied": 932, "missing": 0, "bad": 0},
            "c_record": {"walk_lanes": 932},
            "c_timed": {"replay_lanes": 932, "replay_fallback": 0, "constructed": 0,
                        "replay_edge_copy_bytes": 0},
            "per_pass": False, "traced": False,
        }
    else:
        c["build"] = build
    return c


def rows(walls, gb=2.0):
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            half = gb * 1e9 / 2 / 2**20
            out.append({
                "round": r, "position": pos, "arm": arm, "temp_c_before": 60.0, "rc": 0,
                "timed_out": False, "user_s": 1.0, "sys_s": 0.1, "maxrss_kib": 1000,
                "child": child(arm, walls[arm] * k),
                "imc": {e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0} for e in ph.IMC_EVENTS},
                "imc_idle": {"seconds": 0.25, "rate_bps": 1e8},
                "clock": {"cycles": 4.91e9, "ref-cycles": 3.7e9},
            })
    return out


BASE = {"SCa0nL": 0.0785, "PCa0nL": 0.1000, "RL": 0.150, "PRL": 0.130, "SH": 0.160, "SHL": 0.155,
        "PSHL": 0.135}


def test_pool_faster_no_crossing():
    res = ph.score(rows(BASE), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: pin POOL-FASTER, NO-CROSSING; v0.5.24 POOL-FASTER, NO-CROSSING"), res["outcome"]


def test_pool_slower_on_both():
    res = ph.score(rows(dict(BASE, PRL=0.170, PSHL=0.175)), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: pin POOL-SLOWER, NO-CROSSING; v0.5.24 POOL-SLOWER"), res["outcome"]


def test_crossing():
    res = ph.score(rows(dict(BASE, PRL=0.080)), PROV, smoke=False)
    assert res["summary"]["verdict"]["pin_crossing"] == "CROSSES"


def test_unresolved_on_equal_walls():
    rs = rows(dict(BASE, PRL=0.150))
    # alternate the sign of the pool's difference so the interval straddles 1
    for row in rs:
        if row["arm"] == "PRL":
            row["child"]["wall"] = 0.150 * (1.01 if row["round"] % 2 else 0.99)
        if row["arm"] == "RL":
            row["child"]["wall"] = 0.150
    res = ph.score(rs, PROV, smoke=False)
    assert res["summary"]["verdict"]["pin"] == "POOL-UNRESOLVED", res["outcome"]


def test_void_on_pool_fallback_path():
    rs = rows(BASE)
    rs[3]["child"]["timed_path"] = "stream" if rs[3]["arm"] in ph.POOLED else "pool(9 workers + delivering thread)"
    assert ph.score(rs, PROV, smoke=False)["outcome"].startswith("VOID")


def test_void_on_candidates_not_blocks():
    rs = rows(BASE)
    row = next(r for r in rs if r["arm"] == "PRL")
    row["child"]["candidates"] = BLOCKS + 1
    assert "candidates" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_void_on_wrong_build_or_copy():
    rs = rows(BASE)
    next(r for r in rs if r["arm"] == "SHL")["child"]["build"] = "pin"
    assert "build" in ph.score(rs, PROV, smoke=False)["outcome"]
    rs = rows(BASE)
    next(r for r in rs if r["arm"] == "SH")["child"]["copied_bytes"] = 0
    assert "copied" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_void_on_oracle_supply_missing_and_hash():
    rs = rows(BASE)
    next(r for r in rs if r["arm"] == "PCa0nL")["child"]["c_timed"]["constructed"] = 5
    assert ph.score(rs, PROV, smoke=False)["outcome"].startswith("VOID")
    rs = rows(BASE)
    next(r for r in rs if r["arm"] == "RL")["child"]["hash"] = "0" * 64
    assert "libbzip2" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_void_on_incomplete_grid_and_temperature():
    assert "incomplete" in ph.score(rows(BASE)[:-1], PROV, smoke=False)["outcome"]
    rs = copy.deepcopy(rows(BASE))
    for row in rs:
        if row["arm"] == "SH":
            row["temp_c_before"] = 70.0
    assert "temperature" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
