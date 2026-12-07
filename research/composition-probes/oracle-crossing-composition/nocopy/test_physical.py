"""Scorer tests for the oracle-crossing no-copy follow-up (synthetic rows; no decoding)."""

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
    gb = gb or {"SCM": 2.9, "SCMa": 3.6, "SCMa0": 2.8}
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


BASE = {"SCM": 0.0889, "SCMa": 0.1131, "SCMa0": 0.0850}


def test_copy_price_and_crossing():
    """Removing the copy recovers wall and bytes; codes then help and the pair crosses."""
    walls = dict(BASE, SCMa0=0.0830)
    res = ph.score(rows(walls), PROV, smoke=False)
    s = res["summary"]
    assert res["outcome"].startswith("VALID: COPY-WALL-AND-BYTES"), res["outcome"]
    assert s["codes_without_copy"]["class"] == "CODES-HELP"
    assert s["codes_without_copy"]["crosses"] is True


def test_copy_price_without_crossing():
    """Copy-free recovers but stays above the line: no crossing."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    s = res["summary"]
    assert s["copy_price"]["class"] == "COPY-WALL-AND-BYTES"
    assert s["codes_without_copy"]["crosses"] is False


def test_copy_was_not_the_cause():
    """Copy-free arm as slow as the copying arm: COPY-NEITHER, codes hurt."""
    walls = dict(BASE, SCMa0=0.1131)
    res = ph.score(rows(walls, gb={"SCM": 2.9, "SCMa": 3.6, "SCMa0": 3.6}), PROV, smoke=False)
    s = res["summary"]
    assert s["copy_price"]["class"] == "COPY-NEITHER", res["outcome"]
    assert s["codes_without_copy"]["class"] == "CODES-HURT"


def test_bytes_down_wall_flat():
    """Fewer bytes without a faster wall earns no budget."""
    walls = dict(BASE, SCMa0=0.1131)
    res = ph.score(rows(walls), PROV, smoke=False)
    assert res["summary"]["copy_price"]["class"] == "COPY-BYTES-ONLY", res["outcome"]


def test_missing_counters_leave_bytes_unmeasured():
    """No IMC readings: the wall comparison stands, the bytes are unmeasured, nothing voids."""
    res = ph.score(rows(BASE, imc=False), PROV, smoke=False)
    assert res["summary"]["copy_price"]["class"] == "COPY-WALL-BYTES-UNMEASURED", res["outcome"]


def test_multiplexed_counters_are_not_bytes():
    """A multiplexed IMC reading is not a byte count."""
    rs = rows(BASE)
    rs[4]["imc"]["uncore_imc/data_reads/"]["enabled_pct"] = 80.0
    res = ph.score(rs, PROV, smoke=False)
    assert res["summary"]["copy_price"]["class"].endswith("BYTES-UNMEASURED")


def test_copy_counter_checks_void():
    """The skipped arm must copy nothing; the others must copy the same positive count."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "SCMa0":
            row["child"]["c_timed"]["replay_edge_copy_bytes"] = EDGE
            break
    assert "not skipped" in ph.score(bad, PROV, smoke=False)["outcome"]
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "SCMa":
            row["child"]["c_timed"]["replay_edge_copy_bytes"] = 1
            break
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
        if row["arm"] == "SCMa0":
            row["temp_c_before"] = 70.0
    assert "temperature" in ph.score(rs, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    """Every round holds every arm, in a reproducible order."""
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)


def test_parse_imc_scales_units():
    """Perf's MiB and bare line counts both become bytes."""
    text = "1.5,MiB,uncore_imc/data_reads/,100,100.00,,\n10,,uncore_imc/data_writes/,100,100.00,,\n"
    got = ph.parse_imc(text)
    assert got["uncore_imc/data_reads/"]["bytes"] == 1.5 * 2**20
    assert got["uncore_imc/data_writes/"]["bytes"] == 640
