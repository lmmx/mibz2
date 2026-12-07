"""Scorer tests for lead 6b, choosing the output origin after RLE1 (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}
LANES = 932


def origin(arm):
    """Origin counters a valid child of `arm` reports."""
    o = ph.ORIGINS[arm]
    late = o != "zero"
    return {
        "origin": o,
        "pad": 256,
        "gap_bytes": 3448,
        "padded": LANES if late else 0,
        "fallback": 0,
        "guard_trips": 0,
        "gap_supplied": LANES if o == "supplied" else 0,
        "gap_missing": 0,
        "zero_peak": 600 if late else 0,
        "prefix_moved": 1000 if late else 0,
        "literal_moved": 2000 if late else 0,
        "offset_delivered": LANES if late else 0,
        "normalized": 0,
    }


def child(arm, wall):
    """One synthetic successful child record."""
    return {
        "termination": "success",
        "hash": HASH,
        "out": ph.DECODED_BYTES,
        "wall": wall,
        "threads": 10,
        "window": 32,
        "lazy": True,
        "service": False,
        "pipelined": False,
        "origin": origin(arm),
        "timed_rss": {"reset": True, "before_kb": 1, "peak_kb": 2},
        "copied_bytes": ph.DECODED_BYTES,
        "discarded_bytes": 0,
        "crossing": {
            "walk": ph.WALKS[arm],
            "record_traced": 233,
            "record_refused": 0,
            "store_bytes": 1,
            "supplied": LANES,
            "missing": 0,
            "bad": 0,
            "grown_bytes": 0,
            "grow_ns": 0,
        },
        "c_record": {"walk_lanes": LANES},
        "c_timed": {
            "replay_lanes": LANES,
            "replay_fallback": 0,
            "constructed": 0,
            "replay_walk_ns": 1,
            "replay_edge_copy_ns": 1,
            "replay_edge_copy_bytes": 0,
        },
    }


def rows(walls, gb=None, imc=True):
    """A complete synthetic 12-round grid with small paired noise."""
    gb = gb or {"A": 1.30, "B": 1.28, "C": 1.28}
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            w = walls[arm] * k
            half = gb[arm] * k * 1e9 / 2 / 2**20
            row = {
                "round": r,
                "position": pos,
                "arm": arm,
                "temp_c_before": 60.0,
                "rc": 0,
                "timed_out": False,
                "user_s": 1.0,
                "sys_s": 0.1,
                "maxrss_kib": 1000,
                "child": child(arm, w),
                "imc": {
                    e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0}
                    for e in ph.IMC_EVENTS
                }
                if imc
                else None,
                "imc_idle": {
                    "seconds": 0.25,
                    "rate_bps": 1e8,
                    "rates_bps": {e: 5e7 for e in ph.IMC_EVENTS},
                }
                if imc
                else None,
            }
            out.append(row)
    return out


BASE = {"A": 0.0827, "B": 0.0805, "C": 0.0806}


def test_late_origin_pays():
    """C crosses, beats A in every pairing: the paid start earns the headroom."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    s = res["summary"]
    assert res["outcome"].startswith("VALID: LATE-ORIGIN-PAYS"), res["outcome"]
    assert s["decision"]["credited"] == {"B": True, "C": True}
    assert s["decision"]["changed_cell"] is False
    assert s["arms"]["C"]["bytes_diff_vs_A"][0] < 0


def test_supplied_start_only():
    """Only the supplied start earns it."""
    res = ph.score(rows(dict(BASE, C=0.0830)), PROV, smoke=False)
    assert res["summary"]["decision"]["class"] == "SUPPLIED-START-ONLY", res["outcome"]


def test_no_placement_headroom():
    """Neither challenger beats A: stop this placement route in this cell."""
    res = ph.score(rows(dict(BASE, B=0.0828, C=0.0829)), PROV, smoke=False)
    assert res["summary"]["decision"]["class"] == "NO-PLACEMENT-HEADROOM", res["outcome"]


def test_faster_but_not_crossing_is_not_credited():
    """A paired gain above 83.88 ms is not credited with headroom."""
    res = ph.score(rows({"A": 0.0900, "B": 0.0870, "C": 0.0870}), PROV, smoke=False)
    s = res["summary"]
    assert s["decision"]["credited"] == {"B": False, "C": False}
    assert s["decision"]["changed_cell"] is True  # A crosses in fewer than 8 rounds
    assert "NO-PLACEMENT-HEADROOM" in res["outcome"]


def test_changed_cell_is_labelled():
    """A control outside the restoration run's round range is a changed cell."""
    res = ph.score(rows({"A": 0.0950, "B": 0.0940, "C": 0.0940}), PROV, smoke=False)
    assert res["summary"]["decision"]["changed_cell"] is True
    assert "CHANGED CELL" in res["outcome"], res["outcome"]


def test_missing_counters_leave_bytes_unmeasured():
    """No IMC readings: the wall verdicts stand, bytes are unmeasured, nothing voids."""
    res = ph.score(rows(BASE, imc=False), PROV, smoke=False)
    assert "bytes unmeasured" in res["outcome"], res["outcome"]
    assert res["summary"]["arms"]["C"]["bytes_diff_vs_A"] is None


def test_origin_checks_void():
    """Late blocks missing, a zero arm placing late, a short or missing start, or a
    normalizing copy voids."""
    rs = rows(BASE)
    cases = [
        ("C", "padded", LANES - 1),
        ("A", "padded", 1),
        ("B", "gap_missing", 1),
        ("B", "guard_trips", 1),
        ("C", "gap_supplied", LANES),
        ("C", "normalized", 1),
    ]
    for arm, key, val in cases:
        bad = copy.deepcopy(rs)
        for row in bad:
            if row["arm"] == arm:
                row["child"]["origin"][key] = val
                break
        out = ph.score(bad, PROV, smoke=False)["outcome"]
        assert out.startswith("VOID"), (arm, key, out)


def test_copy_and_delivery_checks_void():
    """Every arm skips the scratch copy and copies exactly the output to the caller."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    bad[0]["child"]["c_timed"]["replay_edge_copy_bytes"] = 1
    assert "not skipped" in ph.score(bad, PROV, smoke=False)["outcome"]
    bad = copy.deepcopy(rs)
    bad[1]["child"]["copied_bytes"] -= 1
    assert "caller copy" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_failed_output_fallback_or_missing_row_voids():
    """Wrong output, a fallback or a missing row voids."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    bad[3]["child"]["hash"] = "0" * 64
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    assert "incomplete grid" in ph.score(rs[:-1], PROV, smoke=False)["outcome"]
    fell = copy.deepcopy(rs)
    fell[1]["child"]["c_timed"]["replay_fallback"] = 1
    assert ph.score(fell, PROV, smoke=False)["outcome"].startswith("VOID")


def test_temperature_mismatch_voids():
    """Unmatched package temperature voids."""
    rs = rows(BASE)
    for row in rs:
        if row["arm"] == "C":
            row["temp_c_before"] = 70.0
    assert "temperature" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    """Every round holds every arm, in a reproducible order."""
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
