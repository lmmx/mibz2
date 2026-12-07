"""Scorer tests for the scanner and worker timeline (synthetic rows and timelines; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}
MS = 1_000_000


def timeline(wall_ms, mode, blocks=8, workers=4):
    """A synthetic timeline. `scan`: the scanner scans each block back to back and workers
    wait for it; `delivery`: the scanner scans fast, then waits on slots while workers
    wait too (a handoff stall)."""
    wall = int(wall_ms * MS)
    per = wall // (blocks + 1)
    scan = [[0, "ThreadStart", -1, 0, 0]]
    t = 0
    issued = []
    for b in range(blocks):
        scan.append([t, "SlotWait", -1, -1, -1])
        if mode == "delivery":
            t += per * 3 // 4  # waiting on a slot
        scan.append([t, "SlotGot", -1, -1, -1])
        t += per // 4 if mode == "delivery" else per - 10
        scan.append([t, "Issued", b, -1, -1])
        issued.append(t)
        t += 5
        scan.append([t, "Enqueued", b, -1, -1])
    scan.append([t, "ThreadEnd", -1, 0, 0])
    ws = []
    for w in range(workers):
        m = [[0, "ThreadStart", -1, 0, 0]]
        for b in range(w, blocks, workers):
            m.append([m[-1][0] + 1, "JobLock", -1, -1, -1])
            got = issued[b] + 100
            m.append([got, "JobGot", b, -1, -1])
            m.append([got + 1, "DecodeStart", b, 0, 0])
            m.append([got + per // 4, "DecodeEnd", b, per // 4, 10])
            m.append([got + per // 4 + 1, "Ready", b, -1, -1])
        m.append([m[-1][0] + 1, "JobLock", -1, -1, -1])
        m.append([wall, "ThreadEnd", -1, 0, 0])
        ws.append({"name": f"mibz2-{w}", "marks": m})
    reader = [[0, "ThreadStart", -1, 0, 0]]
    for b in range(blocks):
        reader.append([issued[b] - 1 if b else 0, "ReadWait", -1, -1, -1])
        reader.append([issued[b] + per // 4 + 200, "Taken", b, -1, -1])
    reader.append([wall, "ThreadEnd", -1, 0, 0])
    return [{"name": "mibz2-scan", "marks": scan}, *ws, {"name": "main", "marks": reader}]


def child(arm, wall, mode="scan"):
    """One synthetic successful child record."""
    c = {
        "termination": "success",
        "hash": HASH,
        "out": ph.DECODED_BYTES,
        "wall": wall,
        "threads": 4,
        "window": 32,
        "lazy": True,
        "service": False,
        "pipelined": False,
        "blocks": 8,
        "crossing": {
            "walk": "codes",
            "record_traced": 233,
            "record_refused": 0,
            "store_bytes": 1,
            "supplied": 932,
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
            "replay_edge_copy_bytes": 0,
        },
        "copied_bytes": 0,
        "per_pass": False,
        "traced": arm in ph.TRACED,
        "timeline": timeline(wall * 1e3, mode) if arm in ph.TRACED else None,
    }
    return c


def rows(walls, mode="scan", imc=True, clock=True):
    """A complete synthetic 12-round grid with small paired noise."""
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            w = walls[arm] * k
            half = 1.0 * k * 1e9 / 2 / 2**20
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
                    "child": child(arm, w, mode),
                    "imc": {
                        e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0}
                        for e in ph.IMC_EVENTS
                    }
                    if imc
                    else None,
                    "imc_idle": {"seconds": 0.25, "rate_bps": 1e8} if imc else None,
                    "clock": {"cycles": 4.91e9, "ref-cycles": 3.7e9} if clock else None,
                }
            )
    return out


BASE = {"SCa0nL": 0.0784, "SCa0nLt": 0.0790, "Ca0nL": 0.1499, "Ca0nLt": 0.1505}


def test_scanner_work_class_and_pool_screen():
    """A scanner busy all along, with workers starved only while it scans, is SCANNER-WORK."""
    res = ph.score(rows(BASE), PROV, smoke=False)
    s = res["summary"]
    assert res["outcome"].startswith("VALID: SCANNER-WORK"), res["outcome"]
    assert s["decomposition"]["Ca0nLt"]["scanner_busy_share"] > 0.85
    assert s["pool_screen"]["verdict"] == "FITS-OPTIMISTICALLY"
    assert abs(s["arms"]["Ca0nL"]["median_clock_ghz"] - 4.91) < 1e-6
    assert "PERTURBED" not in res["outcome"]


def test_delivery_class_names_the_wait():
    """Workers starved while the scanner waits on slots is DELIVERY, naming the slot wait."""
    res = ph.score(rows(BASE, mode="delivery"), PROV, smoke=False)
    assert res["summary"]["class"].startswith("DELIVERY"), res["outcome"]
    assert "slot" in res["summary"]["class"]


def test_overhead_flag():
    """A traced twin more than 3% slower flags the timeline as perturbing, without voiding."""
    res = ph.score(rows(dict(BASE, Ca0nLt=0.1600)), PROV, smoke=False)
    assert res["outcome"].startswith("VALID"), res["outcome"]
    assert "PERTURBED" in res["outcome"]


def test_missing_clock_and_counters_leave_them_unmeasured():
    """No perf readings: clocks n/a, nothing voids."""
    res = ph.score(rows(BASE, imc=False, clock=False), PROV, smoke=False)
    assert res["outcome"].startswith("VALID"), res["outcome"]
    assert "n/a" in res["outcome"]


def test_incomplete_timeline_or_wrong_trace_flag_voids():
    """A traced arm missing a block's marks, or an arm traced wrongly, voids."""
    rs = rows(BASE)
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "Ca0nLt":
            w = row["child"]["timeline"][1]["marks"]
            row["child"]["timeline"][1]["marks"] = [m for m in w if m[1] != "Ready"]
            break
    assert "timeline incomplete" in ph.score(bad, PROV, smoke=False)["outcome"]
    bad = copy.deepcopy(rs)
    for row in bad:
        if row["arm"] == "Ca0nL":
            row["child"]["traced"] = True
            break
    assert "traced" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_parse_clock():
    """perf's CSV lines for cycles and ref-cycles parse; anything else is ignored."""
    text = "# started\n4910000000,,cycles,1.0,100.00,,\n3700000000,,ref-cycles,1.0,100.00,,\n12,MiB,uncore_imc/data_reads/,1,100.00,,\n"
    got = ph.parse_clock(text)
    assert got == {"cycles": 4.91e9, "ref-cycles": 3.7e9}
    assert ph.parse_clock("1,,cycles,1,100.00,,\n") is None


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
