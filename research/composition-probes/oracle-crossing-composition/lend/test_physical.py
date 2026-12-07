"""Scorer tests for the oracle-crossing lending follow-up (synthetic rows; no decoding)."""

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
        "copied_bytes": 0 if arm in ph.LEND else ph.DECODED_BYTES,
    }


def rows(walls, gb=None, imc=True):
    """A complete synthetic 12-round grid with small paired noise."""
    gb = gb or {"SCa0": 1.3, "SCa0L": 1.0, "SCMa0": 1.1, "SCMa0L": 0.8}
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


BASE = {"SCa0": 0.0828, "SCa0L": 0.0700, "SCMa0": 0.0630, "SCMa0L": 0.0520}


def test_lending_helps_and_widens_the_margin():
    """Lending is faster with MTF/RLE2 real and ideal; the real arm crosses with more margin."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    s = res["summary"]
    assert res["outcome"].startswith("VALID: real MTF/RLE2 LEND-HELPS"), res["outcome"]
    assert s["lend_with_ideal_mtf"]["class"] == "LEND-HELPS"
    assert s["crossing"]["SCa0L"]["crosses"] is True
    assert s["crossing"]["SCa0L"]["margin_s"] > s["crossing"]["SCa0"]["margin_s"]


def test_lending_hurts():
    """A slower lending path is LEND-HURTS."""
    res = ph.score(rows(dict(BASE, SCa0L=0.0900)), PROV, smoke=False)
    assert res["summary"]["lend_with_real_mtf"]["class"] == "LEND-HURTS", res["outcome"]
    assert res["summary"]["crossing"]["SCa0L"]["crosses"] is False


def test_missing_counters_leave_bytes_unmeasured():
    """No IMC readings: the wall verdicts stand, bytes are unmeasured, nothing voids."""
    res = ph.score(rows(BASE, imc=False), PROV, smoke=False)
    assert "bytes unmeasured" in res["outcome"], res["outcome"]


def test_reader_copy_counts_void():
    """A lending arm whose reader copied bytes, or a copying arm that copied none, voids."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "SCa0L":
            row["child"]["copied_bytes"] = ph.DECODED_BYTES
            break
    assert "reader copied" in ph.score(bad, PROV, smoke=False)["outcome"]
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "SCMa0":
            row["child"]["copied_bytes"] = 0
            break
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")


def test_scratch_copy_must_be_skipped():
    """Every arm is copy-free; a scratch copy voids."""
    rs = rows(BASE)
    for row in rs:
        if row["arm"] == "SCa0":
            row["child"]["c_timed"]["replay_edge_copy_bytes"] = EDGE
            break
    assert "not skipped" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_failed_output_or_missing_row_voids():
    """Wrong output or a missing row voids."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    bad[3]["child"]["hash"] = "0" * 64
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    assert "incomplete grid" in ph.score(rs[:-1], PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    """Every round holds every arm, in a reproducible order."""
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
