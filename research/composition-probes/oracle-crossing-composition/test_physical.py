"""Scorer tests for the oracle-crossing composition follow-up (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}


def child(arm, wall, grow_ns=0):
    """One synthetic successful child record."""
    walk = ph.WALKS.get(arm, "shipped")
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
            "grow_ns": grow_ns,
        },
        "c_record": {"walk_lanes": 932},
        "c_timed": {
            "replay_lanes": 932,
            "constructed": 0,
            "replay_walk_ns": 1,
            "replay_edge_copy_ns": 1,
        },
    }


def rows(walls, grow=None):
    """A complete synthetic 12-round grid with small paired noise."""
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            w = walls[arm] * (1 + 0.002 * ((r * 7 + pos) % 5 - 2))
            c = child(arm, w, (grow or {}).get(arm, 0))
            out.append(
                {
                    "round": r,
                    "position": pos,
                    "arm": arm,
                    "temp_c_before": 60.0,
                    "rc": 0,
                    "timed_out": False,
                    "user_s": 1.0,
                    "sys_s": 0.1,
                    "maxrss_kib": 1000,
                    "child": c,
                }
            )
    return out


BASE = {
    "SC": 0.1075,
    "SCv": 0.1072,
    "SCa": 0.0961,
    "SCM": 0.0892,
    "SCMa": 0.0790,
    "SCMab": 0.0820,
    "real-default": 0.1655,
}


def test_compose_and_cross():
    """Most of the codes saving survives ideal MTF/RLE2 and the pair crosses."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    s = res["summary"]
    assert res["outcome"].startswith("VALID: COMPOSE"), res["outcome"]
    assert s["verdicts"]["SCMa"] == "CROSSES"
    assert s["verdicts"]["SCM"] == "NOT-CROSSED"
    assert s["primary"]["retained_share"] > ph.COMPOSE_SHARE
    assert "the pair crosses" in s["reading"]


def test_overlap():
    """No detectable codes saving on top of ideal MTF/RLE2 is OVERLAP."""
    res = ph.score(rows(dict(BASE, SCMa=0.0893, SCMab=0.0895)), PROV, smoke=False)
    assert res["summary"]["primary"]["composition"] == "OVERLAP", res["outcome"]
    assert "does not cross" in res["summary"]["reading"]


def test_partial():
    """A real but reduced saving is PARTIAL, even when it does not cross."""
    res = ph.score(rows(dict(BASE, SCMa=0.0860)), PROV, smoke=False)
    p = res["summary"]["primary"]
    assert p["composition"] == "PARTIAL", res["outcome"]
    assert 0 < p["retained_share"] < ph.COMPOSE_SHARE
    assert res["summary"]["verdicts"]["SCMa"] == "NOT-CROSSED"


def test_sized_buffer_is_conditional_not_a_crossing():
    """Discounting buffer growth in the spans diagnostic is reported apart, never as a crossing."""
    walls = dict(BASE, SCMa=0.0860, SCMab=0.0845)
    res = ph.score(rows(walls, grow={"SCMab": 10_000_000}), PROV, smoke=False)
    assert res["summary"]["verdicts"]["SCMab"] == "CROSSES-ONLY-WITH-SIZED-BUFFER"


def test_vendoring_control_voids():
    """A vendored copy outside the band voids the attempt."""
    walls = dict(BASE, SCv=0.1075 * 1.05)
    assert ph.score(rows(walls), PROV, smoke=False)["outcome"].startswith("VOID: vendored")


def test_failed_or_wrong_output_voids():
    """Wrong output, a missing row or missing supplied information voids."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    bad[3]["child"]["hash"] = "0" * 64
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    assert "incomplete grid" in ph.score(rs[:-1], PROV, smoke=False)["outcome"]
    fell = copy.deepcopy(rs)
    for row in fell:
        if row["arm"] == "SCMa":
            row["child"]["crossing"]["missing"] = 1
            break
    assert ph.score(fell, PROV, smoke=False)["outcome"].startswith("VOID")


def test_temperature_mismatch_voids():
    """Unmatched package temperature voids."""
    rs = rows(BASE)
    for row in rs:
        if row["arm"] == "SCMa":
            row["temp_c_before"] = 70.0
    assert "temperature" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    """Every round holds every arm, in a reproducible order."""
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)


def test_unreadable_temperature_voids_outside_smoke():
    """A missing package temperature voids a real run but not a smoke run."""
    rs = rows(BASE)
    rs[5]["temp_c_before"] = None
    assert "temperature unreadable" in ph.score(rs, PROV, smoke=False)["outcome"]
    assert ph.score(rs, PROV, smoke=True)["outcome"].startswith("SMOKE VALID")
