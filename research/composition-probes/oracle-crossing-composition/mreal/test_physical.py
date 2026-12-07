"""Scorer tests for the oracle-crossing real-MTF follow-up (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}
EDGE = 425_081_296


def child(arm, wall):
    """One synthetic successful child record."""
    walk = ph.WALKS[arm]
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
        "crossing": {
            "walk": walk,
            "record_traced": 233,
            "record_refused": 0,
            "store_bytes": 1,
            "supplied": 0 if walk == "shipped" else 932,
            "missing": 0,
            "bad": 0,
            "grown_bytes": 0,
            "grow_ns": 0,
        },
        "c_record": {"walk_lanes": 932},
        "c_timed": {
            "replay_lanes": 932,
            "replay_fallback": 0,
            "constructed": 0,
            "replay_walk_ns": 1,
            "replay_edge_copy_ns": 1,
            "replay_edge_copy_bytes": 0 if arm in ph.SKIP_COPY else EDGE,
        },
    }


def rows(walls, gb=None, imc=True):
    """A complete synthetic 12-round grid with small paired noise."""
    gb = gb or {"SC": 1.7, "SCa0": 1.3, "SCMa0": 1.1}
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
                "imc_idle": {"seconds": 0.25, "rate_bps": 1e8} if imc else None,
            }
            out.append(row)
    return out


BASE = {"SC": 0.1075, "SCa0": 0.0800, "SCMa0": 0.0647}


def test_real_mtf_still_crosses():
    """Real MTF/RLE2 spends part of the headroom and the arm still crosses."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    s = res["summary"]
    assert res["outcome"].startswith("VALID: REAL-MTF-STILL-CROSSES"), res["outcome"]
    assert 0 < s["real_mtf"]["spent_share"] < 1
    assert s["codes_with_real_mtf"]["class"] == "CODES-HELP"


def test_real_mtf_spends_the_headroom():
    """Real MTF/RLE2 pushes the arm above 83.88 ms."""
    res = ph.score(rows(dict(BASE, SCa0=0.0950)), PROV, smoke=False)
    s = res["summary"]
    assert s["real_mtf"]["class"] == "REAL-MTF-SPENDS-THE-HEADROOM", res["outcome"]
    assert s["real_mtf"]["spent_share"] > 1
    assert s["real_mtf"]["crosses"] is False


def test_codes_hurt_with_real_mtf():
    """Supplied codes slower than the shipped walk with real MTF/RLE2."""
    res = ph.score(rows(dict(BASE, SCa0=0.1150)), PROV, smoke=False)
    assert res["summary"]["codes_with_real_mtf"]["class"] == "CODES-HURT", res["outcome"]


def test_missing_counters_leave_bytes_unmeasured():
    """No IMC readings: the wall verdicts stand, bytes are unmeasured, nothing voids."""
    res = ph.score(rows(BASE, imc=False), PROV, smoke=False)
    assert "bytes unmeasured" in res["outcome"], res["outcome"]
    assert res["summary"]["real_mtf"]["bytes_diff_SCa0_SCMa0"] is None


def test_copy_counter_checks_void():
    """Copy-free arms must copy nothing; the control must copy a positive count."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "SCa0":
            row["child"]["c_timed"]["replay_edge_copy_bytes"] = EDGE
            break
    assert "not skipped" in ph.score(bad, PROV, smoke=False)["outcome"]
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "SC":
            row["child"]["c_timed"]["replay_edge_copy_bytes"] = 0
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")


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
        if row["arm"] == "SCa0":
            row["temp_c_before"] = 70.0
    assert "temperature" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    """Every round holds every arm, in a reproducible order."""
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
