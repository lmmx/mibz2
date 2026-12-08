"""Scorer tests for the staggered-phase pool against the ungated pool (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}
BLOCKS = 40


def path(arm):
    g = ph.GATE[arm]
    return f"pool(9 workers, decode gate {g} + delivering thread)" if g else "pool(9 workers + delivering thread)"


def child(arm, wall):
    return {
        "termination": "success", "hash": HASH, "out": ph.DECODED_BYTES, "wall": wall,
        "threads": 8, "window": 32, "lazy": True, "service": False, "pipelined": False, "blocks": BLOCKS,
        "crossing": {"walk": "codes", "record_traced": 233, "record_refused": 0, "store_bytes": 1,
                     "supplied": 932, "missing": 0, "bad": 0, "grown_bytes": 0, "grow_ns": 0},
        "c_record": {"walk_lanes": 932},
        "c_timed": {"replay_lanes": 932, "replay_fallback": 0, "constructed": 0, "replay_walk_ns": 1,
                    "replay_edge_copy_ns": 1, "replay_edge_copy_bytes": 0},
        "copied_bytes": 0, "per_pass": False, "timed_path": path(arm),
        "layout": "pool: 9 workers ...", "candidates": BLOCKS,
        "traced": False, "timeline": None, "pool_stats": [0] * 11,
    }


def rows(walls, gb=None):
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            half = (gb or {}).get(arm, 2.6) * k * 1e9 / 2 / 2**20
            out.append({
                "round": r, "position": pos, "arm": arm, "temp_c_before": 60.0, "rc": 0, "timed_out": False,
                "user_s": 1.0, "sys_s": 0.1, "maxrss_kib": 1000, "child": child(arm, walls[arm] * k),
                "imc": {e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0} for e in ph.IMC_EVENTS},
                "imc_idle": {"seconds": 0.25, "rate_bps": 1e8}, "clock": {"cycles": 4.91e9, "ref-cycles": 3.7e9},
            })
    return out


BASE = {"PCa0nL": 0.1000, "PG7Ca0nL": 0.0950, "PG6Ca0nL": 0.1050}
GB = {"PCa0nL": 2.6, "PG7Ca0nL": 2.2, "PG6Ca0nL": 2.0}


def test_primary_faster_secondary_slower():
    res = ph.score(rows(BASE, gb=GB), PROV, smoke=False)
    o = res["outcome"]
    assert o.startswith("VALID: primary PG7Ca0nL FASTER, LESS-TRAFFIC"), o
    assert "secondary PG6Ca0nL SLOWER, LESS-TRAFFIC" in o, o


def test_unresolved():
    res = ph.score(rows(dict(BASE, PG7Ca0nL=0.1000), gb=dict(GB, PG7Ca0nL=2.6)), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: primary PG7Ca0nL WALL-UNRESOLVED, TRAFFIC-UNRESOLVED"), res["outcome"]


def test_crossing_rounds_counted():
    res = ph.score(rows(dict(BASE, PG7Ca0nL=0.0800), gb=GB), PROV, smoke=False)
    assert "rounds at or below 83.88 ms 12/12" in res["outcome"], res["outcome"]


def test_ungated_path_on_a_gated_arm_voids():
    bad = copy.deepcopy(rows(BASE, gb=GB))
    for row in bad:
        if row["arm"] == "PG7Ca0nL":
            row["child"]["timed_path"] = "pool(9 workers + delivering thread)"
            break
    assert "timed path" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_output_mismatch_voids():
    bad = copy.deepcopy(rows(BASE, gb=GB))
    bad[4]["child"]["hash"] = "0" * 64
    assert "differs from libbzip2" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
