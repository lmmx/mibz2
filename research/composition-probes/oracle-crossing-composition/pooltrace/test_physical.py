"""Scorer tests for the pool timeline and buffer counts (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}
MS = 1_000_000
BLOCKS = 40


def timeline(wall_ms, hold_ms):
    """Nine workers decode 40 blocks; each finished block waits `hold_ms` before delivery."""
    wall = int(wall_ms * MS)
    per = wall // (BLOCKS + 2)
    ws = {w: [[0, "ThreadStart", -1, 0, 0]] for w in range(9)}
    main = [[0, "ThreadStart", -1, 0, 0]]
    for b in range(BLOCKS):
        w = b % 9
        t = b * per
        ws[w] += [[t, "SlotWait", -1, -1, -1], [t + 1, "SlotGot", b, -1, -1], [t + 2, "JobGot", b, -1, -1],
                  [t + 3, "DecodeStart", b, 0, 0], [t + per // 2, "DecodeEnd", b, 1, 0], [t + per // 2 + 1, "Ready", b, -1, -1]]
        main += [[t, "ReadWait", -1, -1, -1], [t + per // 2 + 1 + int(hold_ms * MS), "Taken", b, -1, -1]]
    for w in ws:
        ws[w].append([wall, "ThreadEnd", -1, 0, 0])
    main.append([wall, "ThreadEnd", -1, 0, 0])
    return [{"name": f"pool-{w}", "marks": m} for w, m in ws.items()] + [{"name": "main", "marks": main}]


def child(arm, wall, hold_ms=0.1, stats=None):
    traced = arm in ph.TRACED
    return {
        "termination": "success", "hash": HASH, "out": ph.DECODED_BYTES, "wall": wall,
        "threads": 8, "window": 32, "lazy": True, "service": False, "pipelined": False, "blocks": BLOCKS,
        "crossing": {"walk": "codes", "record_traced": 233, "record_refused": 0, "store_bytes": 1,
                     "supplied": 932, "missing": 0, "bad": 0, "grown_bytes": 0, "grow_ns": 0},
        "c_record": {"walk_lanes": 932},
        "c_timed": {"replay_lanes": 932, "replay_fallback": 0, "constructed": 0, "replay_walk_ns": 1,
                    "replay_edge_copy_ns": 1, "replay_edge_copy_bytes": 0},
        "copied_bytes": 0, "per_pass": False, "timed_path": "pool(9 workers + delivering thread)",
        "layout": "pool: 9 workers ...", "candidates": BLOCKS,
        "traced": traced,
        "timeline": timeline(wall * 1e3, hold_ms) if traced else None,
        "pool_stats": (stats or [2, BLOCKS - 2, 2 * 500_000, 0, BLOCKS, 0, 12, 6_000_000, 0, 2, 2_000_000]) if traced else [0] * 11,
    }


def rows(walls, hold_ms=0.1, stats=None):
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            half = 2.6 * k * 1e9 / 2 / 2**20
            out.append({
                "round": r, "position": pos, "arm": arm, "temp_c_before": 60.0, "rc": 0, "timed_out": False,
                "user_s": 1.0, "sys_s": 0.1, "maxrss_kib": 1000, "child": child(arm, walls[arm] * k, hold_ms, stats),
                "imc": {e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0} for e in ph.IMC_EVENTS},
                "imc_idle": {"seconds": 0.25, "rate_bps": 1e8}, "clock": {"cycles": 4.91e9, "ref-cycles": 3.7e9},
            })
    return out


BASE = {"PCa0nL": 0.1000, "PCa0nLt": 0.1005}


def test_quiet_pool_names_nothing():
    res = ph.score(rows(BASE), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: flags none; next single change: none named"), res["outcome"]


def test_fresh_outputs_name_output_reuse():
    stats = [30, 10, 30 * 500_000, 0, BLOCKS, 0, 12, 6_000_000, 0, 9, 9_000_000]
    res = ph.score(rows(BASE, stats=stats), PROV, smoke=False)
    assert "ALLOCATION-OUTPUT" in res["summary"]["flags"]
    assert res["summary"]["next"] == "reuse output buffers", res["outcome"]


def test_symbol_growth_named_separately():
    stats = [2, 38, 1_000_000, 0, BLOCKS, 0, 12, 6_000_000, 0, 20, 40_000_000]
    res = ph.score(rows(BASE, stats=stats), PROV, smoke=False)
    assert res["summary"]["flags"] == ["ALLOCATION-SYMBOLS"], res["outcome"]
    assert res["summary"]["next"] == "reuse symbol buffers"


def test_long_holds_are_a_pile_up():
    """Blocks finished long before they are delivered: on average many are held."""
    res = ph.score(rows(BASE, hold_ms=60.0), PROV, smoke=False)
    assert "PILE-UP" in res["summary"]["flags"], res["outcome"]
    assert res["summary"]["next"] == "a tighter in-flight window"
    assert res["summary"]["decomposition"]["time_half_window_held_ns"] > 0


def test_overhead_flag_and_incomplete_timeline():
    res = ph.score(rows(dict(BASE, PCa0nLt=0.1100)), PROV, smoke=False)
    assert "PERTURBED" in res["outcome"], res["outcome"]
    bad = copy.deepcopy(rows(BASE))
    for row in bad:
        if row["arm"] == "PCa0nLt":
            m = row["child"]["timeline"][-1]["marks"]
            row["child"]["timeline"][-1]["marks"] = [x for x in m if not (x[1] == "Taken" and x[2] == 3)]
            break
    assert "timeline incomplete" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
