"""Scorer tests for the whole-block pool in the faithful cell (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}


def child(arm, wall):
    """One synthetic successful child record."""
    return {
        "termination": "success",
        "hash": HASH,
        "out": ph.DECODED_BYTES,
        "wall": wall,
        "threads": 8,
        "window": 32,
        "lazy": True,
        "service": False,
        "pipelined": False,
        "blocks": 1724,
        "crossing": {"walk": "codes", "record_traced": 233, "record_refused": 0, "store_bytes": 1,
                     "supplied": 932, "missing": 0, "bad": 0, "grown_bytes": 0, "grow_ns": 0},
        "c_record": {"walk_lanes": 932},
        "c_timed": {"replay_lanes": 932, "replay_fallback": 0, "constructed": 0, "replay_walk_ns": 1,
                    "replay_edge_copy_ns": 1, "replay_edge_copy_bytes": 0},
        "copied_bytes": 0,
        "per_pass": False,
        "timed_path": "pool(9 workers + delivering thread)" if arm in ph.POOLED else "stream",
        "traced": False,
        "timeline": None,
        "candidates": 1724 if arm in ph.POOLED else 0,
        "layout": "pool: 9 workers ..." if arm in ph.POOLED else "stream: 8 workers ...",
    }


def rows(walls, imc=True):
    """A complete synthetic 12-round grid with small paired noise."""
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            half = 1.0 * k * 1e9 / 2 / 2**20
            out.append({
                "round": r, "position": pos, "arm": arm, "temp_c_before": 60.0, "rc": 0,
                "timed_out": False, "user_s": 1.0, "sys_s": 0.1, "maxrss_kib": 1000,
                "child": child(arm, walls[arm] * k),
                "imc": {e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0} for e in ph.IMC_EVENTS} if imc else None,
                "imc_idle": {"seconds": 0.25, "rate_bps": 1e8} if imc else None,
                "clock": {"cycles": 4.91e9, "ref-cycles": 3.7e9},
            })
    return out


BASE = {"SCa0nL": 0.0790, "Ca0nL": 0.1500, "PCa0nL": 0.0820}


def test_pool_crosses():
    res = ph.score(rows(BASE), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: POOL-CROSSES"), res["outcome"]
    assert abs(res["summary"]["pool"]["share_of_restored_cost_recovered"] - (0.150 - 0.082) / (0.150 - 0.079)) < 1e-3


def test_pool_helps_without_crossing_and_hurts():
    res = ph.score(rows(dict(BASE, PCa0nL=0.1000)), PROV, smoke=False)
    assert res["summary"]["pool"]["class"] == "POOL-HELPS", res["outcome"]
    assert "does not cross" in res["outcome"]
    res = ph.score(rows(dict(BASE, PCa0nL=0.1700)), PROV, smoke=False)
    assert res["summary"]["pool"]["class"] == "POOL-HURTS", res["outcome"]
    res = ph.score(rows(dict(BASE, PCa0nL=0.1500)), PROV, smoke=False)
    assert res["summary"]["pool"]["class"] == "POOL-UNRESOLVED", res["outcome"]


def test_missing_counters_leave_bytes_unmeasured():
    res = ph.score(rows(BASE, imc=False), PROV, smoke=False)
    assert "bytes unmeasured" in res["outcome"], res["outcome"]


def test_wrong_timed_path_voids():
    """A pool arm that ran on the stream decoder (or the reverse) voids."""
    bad = copy.deepcopy(rows(BASE))
    for row in bad:
        if row["arm"] == "PCa0nL":
            row["child"]["timed_path"] = "stream"
            break
    assert "timed path" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_failed_output_or_missing_row_voids():
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    bad[3]["child"]["hash"] = "0" * 64
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    assert "incomplete grid" in ph.score(rs[:-1], PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)


def test_false_candidates_void():
    """A pool arm whose finder found other than exactly the blocks voids."""
    bad = copy.deepcopy(rows(BASE))
    for row in bad:
        if row["arm"] == "PCa0nL":
            row["child"]["candidates"] = 1725
            break
    assert "pool candidates" in ph.score(bad, PROV, smoke=False)["outcome"]
