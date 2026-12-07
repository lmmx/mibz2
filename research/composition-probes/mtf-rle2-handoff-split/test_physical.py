"""Scorer tests for the MTF/RLE2 handoff split (synthetic rows; no decoding)."""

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
        "blocks": 1724,
        "real_replay_smr": [
            [0, 1724],
            [0, 1724] if arm == "SCMa0" else [1724 - (1500 if arm in ph.SHAPED else 0), 0],
            [1724, 0],
        ],
        "shape": {
            "input": ph.INPUTS[arm],
            "blocks": 1500,
            "distinct": 400,
            "store_bytes": 1,
            "entries": 1,
            "long": 0,
            "shaped": 1500 if arm in ph.SHAPED else 0,
            "missing": 0,
            "refused": 0,
            "record_bad": 0,
        },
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
    gb = gb or {"SC": 1.7, "SCa0": 1.3, "SCa0t": 1.25, "SCa0s": 1.2, "SCMa0": 1.1}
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


BASE = {"SC": 0.1075, "SCa0": 0.0828, "SCa0t": 0.0800, "SCa0s": 0.0760, "SCMa0": 0.0630}


def test_shape_buys_time_and_steps_telescope():
    """The supplied shape saves part of the handoff; the three steps sum to the total."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    h = res["summary"]["handoff_split"]
    assert res["outcome"].startswith("VALID: SHAPE-BUYS-TIME"), res["outcome"]
    assert all(v["class"] == "SAVES" for v in h["steps"].values()), h["steps"]
    total = sum(v["saving_s"][0] for v in h["steps"].values())
    assert abs(total - h["total_SCa0_minus_SCMa0_s"][0]) < 1e-12
    assert 0 < h["primary"]["share_of_total"] < 0.5
    assert h["SCa0s_crosses"] is True


def test_shape_buys_most():
    """A shape that removes most of the handoff's price is marked so."""
    res = ph.score(rows(dict(BASE, SCa0s=0.0680)), PROV, smoke=False)
    assert res["summary"]["handoff_split"]["primary"]["class"] == "SHAPE-BUYS-MOST", res["outcome"]


def test_shape_costs_or_unresolved():
    """A shape arm slower than the real front costs time; an equal one is unresolved."""
    res = ph.score(rows(dict(BASE, SCa0s=0.0900, SCa0t=0.0920)), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: SHAPE-COSTS-TIME"), res["outcome"]
    res = ph.score(rows(dict(BASE, SCa0s=0.0828, SCa0t=0.0828)), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: SHAPE-UNRESOLVED"), res["outcome"]


def test_shape_counters_void():
    """A shape arm that fell back, a wrong input, or an inexact record voids."""
    rs = rows(BASE)
    for key, val in (("refused", 1), ("missing", 1), ("record_bad", 1), ("shaped", 0)):
        bad = copy.deepcopy(rs)
        for row in bad:
            if row["arm"] == "SCa0s":
                row["child"]["shape"][key] = val
                break
        assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID"), key
    bad = copy.deepcopy(rs)
    bad[2]["child"]["shape"]["input"] = "real" if bad[2]["arm"] != "SC" else "shape"
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "SCa0t":
            row["child"]["real_replay_smr"][1] = [1724, 0]
            break
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")


def test_missing_counters_leave_bytes_unmeasured():
    """No IMC readings: the wall verdicts stand, bytes are unmeasured, nothing voids."""
    res = ph.score(rows(BASE, imc=False), PROV, smoke=False)
    assert "bytes unmeasured" in res["outcome"], res["outcome"]
    assert res["summary"]["handoff_split"]["primary"]["bytes_saving"] is None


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
