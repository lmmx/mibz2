"""Scorer tests for lead 9, the late output origin under lent delivery (synthetic rows; no decoding)."""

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
        "offset_lent": LANES if late else 0,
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
        "lend": True,
        "copied_bytes": 0,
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
    gb = gb or {"AL": 1.26, "CL": 1.22}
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


BASE = {"AL": 0.0808, "CL": 0.0790}


def test_lent_origin_helps():
    """CL beats AL in every pairing: the late origin's saving reaches the wall when lent."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    s = res["summary"]
    assert res["outcome"].startswith("VALID: LENT-ORIGIN-HELPS"), res["outcome"]
    assert s["decision"]["changed_cell"] is False
    assert s["decision"]["crossing"] == ["AL", "CL"]
    assert s["decision"]["lowest_crossing_arm"] == "CL"
    assert abs(s["decision"]["median_saved_ms"] - 1.8) < 0.05
    assert s["arms"]["CL"]["bytes_diff_vs_AL"][0] < 0
    assert "margin" in res["outcome"]


def test_lent_origin_hurts():
    """CL slower in every pairing."""
    res = ph.score(rows(dict(BASE, CL=0.0825)), PROV, smoke=False)
    assert res["summary"]["decision"]["class"] == "LENT-ORIGIN-HURTS", res["outcome"]


def test_lent_origin_unresolved():
    """An interval straddling 1 is unresolved, whatever the medians."""
    rs = rows(dict(BASE, CL=BASE["AL"]))
    for row in rs:
        if row["arm"] == "CL":
            row["child"]["wall"] *= 1.01 if row["round"] % 2 else 0.99
    res = ph.score(rs, PROV, smoke=False)
    assert res["summary"]["decision"]["class"] == "LENT-ORIGIN-UNRESOLVED", res["outcome"]


def test_no_crossing_reported():
    """Both above 83.88 ms: nothing crosses and the control is a changed cell."""
    res = ph.score(rows({"AL": 0.0870, "CL": 0.0860}), PROV, smoke=False)
    s = res["summary"]
    assert s["decision"]["crossing"] == []
    assert s["decision"]["lowest_crossing_arm"] is None
    assert s["decision"]["changed_cell"] is True
    assert "LENT-ORIGIN-HELPS" in res["outcome"]


def test_changed_cell_is_labelled():
    """A control outside the lend run's round range is a changed cell."""
    res = ph.score(rows({"AL": 0.0950, "CL": 0.0940}), PROV, smoke=False)
    assert res["summary"]["decision"]["changed_cell"] is True
    assert "CHANGED CELL" in res["outcome"], res["outcome"]


def test_missing_counters_leave_bytes_unmeasured():
    """No IMC readings: the wall verdict stands, bytes are unmeasured, nothing voids."""
    res = ph.score(rows(BASE, imc=False), PROV, smoke=False)
    assert "bytes unmeasured" in res["outcome"], res["outcome"]
    assert res["summary"]["arms"]["CL"]["bytes_diff_vs_AL"] is None


def test_origin_checks_void():
    """Late blocks missing, a zero arm placing or lending late, a recorded start used, a
    normalizing copy, or an offset block delivered but not lent voids."""
    rs = rows(BASE)
    cases = [
        ("CL", "padded", LANES - 1),
        ("AL", "padded", 1),
        ("AL", "offset_lent", 1),
        ("CL", "gap_supplied", LANES),
        ("CL", "normalized", 1),
        ("CL", "offset_lent", LANES - 1),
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
    """Every arm skips the scratch copy, lends, and copies nothing to the caller."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    bad[0]["child"]["c_timed"]["replay_edge_copy_bytes"] = 1
    assert "not skipped" in ph.score(bad, PROV, smoke=False)["outcome"]
    bad = copy.deepcopy(rs)
    bad[1]["child"]["copied_bytes"] = 1
    assert "caller copy" in ph.score(bad, PROV, smoke=False)["outcome"]
    bad = copy.deepcopy(rs)
    bad[1]["child"]["lend"] = False
    assert "delivery path" in ph.score(bad, PROV, smoke=False)["outcome"]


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
        if row["arm"] == "CL":
            row["temp_c_before"] = 70.0
    assert "temperature" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    """Every round holds every arm, in a reproducible order."""
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
