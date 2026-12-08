"""Scorer tests for the pool byte-admission screen (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "threads": 10, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}
MS = 1_000_000
BLOCKS = 40


def sizes():
    """Delivery-order block sizes summing to the decoded bytes."""
    per = ph.DECODED_BYTES // BLOCKS
    return [per] * (BLOCKS - 1) + [ph.DECODED_BYTES - per * (BLOCKS - 1)]


def timeline(wall_ms, hold_ms, dec):
    """Nine workers decode 40 blocks; each decode takes `dec` of a block's slot and each
    finished block waits `hold_ms` before delivery."""
    wall = int(wall_ms * MS)
    per = wall // (BLOCKS + 2)
    ws = {w: [[0, "ThreadStart", -1, 0, 0]] for w in range(9)}
    main = [[0, "ThreadStart", -1, 0, 0]]
    for b in range(BLOCKS):
        w = b % 9
        t = b * per
        end = t + 3 + int(per * dec)
        ws[w] += [[t, "SlotWait", -1, -1, -1], [t + 1, "SlotGot", b, -1, -1], [t + 2, "JobGot", b, -1, -1],
                  [t + 3, "DecodeStart", b, 0, 0], [end, "DecodeEnd", b, 1, 0], [end + 1, "Ready", b, -1, -1]]
        main += [[t, "ReadWait", -1, -1, -1], [end + 1 + int(hold_ms * MS), "Taken", b, -1, -1]]
    for w in ws:
        ws[w].append([wall, "ThreadEnd", -1, 0, 0])
    main.append([wall, "ThreadEnd", -1, 0, 0])
    return [{"name": f"pool-{w}", "marks": m} for w, m in ws.items()] + [{"name": "main", "marks": main}]


def child(arm, wall, hold_ms, dec):
    traced = arm in ph.TRACED
    pooled = arm in ph.POOLED
    return {
        "termination": "success", "hash": HASH, "out": ph.DECODED_BYTES, "wall": wall,
        "threads": 8, "window": 32, "lazy": True, "service": False, "pipelined": False, "blocks": BLOCKS,
        "crossing": {"walk": "codes", "record_traced": 233, "record_refused": 0, "store_bytes": 1,
                     "supplied": 932, "missing": 0, "bad": 0, "grown_bytes": 0, "grow_ns": 0},
        "c_record": {"walk_lanes": 932},
        "c_timed": {"replay_lanes": 932, "replay_fallback": 0, "constructed": 0, "replay_walk_ns": 1,
                    "replay_edge_copy_ns": 1, "replay_edge_copy_bytes": 0},
        "copied_bytes": 0, "per_pass": False,
        "timed_path": "pool(9 workers + delivering thread)" if pooled else "stream",
        "layout": "pool: 9 workers ..." if pooled else "stream: 8 workers ...",
        "candidates": BLOCKS if pooled else 0,
        "pool_window": ph.window_of(arm, 9) if pooled else 0,
        "pool_budget": ph.admission_of(arm, 9)[1] if pooled else 0,
        "pool_floor": ph.admission_of(arm, 9)[2] if pooled else 0,
        "block_sizes": sizes() if traced else [],
        "traced": traced,
        "timeline": timeline(wall * 1e3, hold_ms, dec) if traced else None,
        "pool_stats": [2, BLOCKS - 2, 1_000_000, 0, BLOCKS, 0, 12, 6_000_000, 0, 2, 2_000_000] if traced else [0] * 11,
    }


WALL = {a: 0.1000 for a in ph.ARMS} | {a + "t": 0.1015 for a in ph.UNTRACED_POOL} | {"Ca0nL": 0.150}
GB = {a: 2.6 for a in ph.ARMS} | {"Ca0nL": 1.0}
HOLD = {a: 0.5 for a in ph.TRACED}
DEC = {a: 0.5 for a in ph.TRACED}


def rows(walls=WALL, gb=GB, hold=HOLD, dec=DEC):
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            half = gb[arm] * k * 1e9 / 2 / 2**20
            out.append({
                "round": r, "position": pos, "arm": arm, "temp_c_before": 60.0, "rc": 0, "timed_out": False,
                "user_s": 1.0, "sys_s": 0.1, "maxrss_kib": 1000,
                "child": child(arm, walls[arm] * k, hold.get(arm, 0), dec.get(arm, 0)),
                "imc": {e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0} for e in ph.IMC_EVENTS},
                "imc_idle": {"seconds": 0.25, "rate_bps": 1e8,
                             "event_rate_bps": {e: 5e7 for e in ph.IMC_EVENTS}},
                "clock": {"cycles": 4.91e9, "ref-cycles": 3.7e9},
            })
    return out


def test_no_gain_when_no_arm_is_faster():
    res = ph.score(rows(walls=WALL | {"PB12Ca0nL": 0.110}), PROV, smoke=False)
    out = res["outcome"]
    assert out.startswith("VALID:"), out
    assert "OUTCOME: NO-GAIN" in out, out
    assert res["summary"]["verdict"]["PB12Ca0nL"]["wall"] == "SLOWER"
    assert res["summary"]["separation"]["best"] is None


def test_candidate_names_the_fastest_arm():
    res = ph.score(rows(walls=WALL | {"PB4Ca0nL": 0.095, "PB12Ca0nL": 0.097}), PROV, smoke=False)
    sep = res["summary"]["separation"]
    assert sep["outcome"] == "CANDIDATE" and sep["best"] == "PB4Ca0nL", sep
    assert "OUTCOME: CANDIDATE" in res["outcome"]


def test_mechanism_labels():
    """A budget that idles decoders and cuts waiting is labelled so; labels never set the outcome."""
    res = ph.score(rows(hold=HOLD | {"PB1Ca0nLt": 0.1}, dec=DEC | {"PB1Ca0nLt": 0.3}), PROV, smoke=False)
    m = res["summary"]["separation"]["mechanism"]["PB1Ca0nLt"]
    assert m["concurrency"] == "CONCURRENCY-LOST" and m["waiting"] == "WAITING-LESS", m
    assert m["decode_sum_diff_ns"][0] < 0
    assert res["summary"]["separation"]["mechanism"]["PB4Ca0nLt"]["concurrency"] == "CONCURRENCY-HELD"
    assert "OUTCOME: NO-GAIN" in res["outcome"]


def test_wall_reported_beside_traffic():
    res = ph.score(rows(walls=WALL | {"PB4Ca0nL": 0.095}), PROV, smoke=False)
    v = res["summary"]["verdict"]["PB4Ca0nL"]
    assert v["wall"] == "FASTER" and v["bytes"] == "TRAFFIC-UNRESOLVED"
    assert abs(v["ms_moved"] - 5.0) < 0.5
    assert "budget 4 MiB FASTER/TRAFFIC-UNRESOLVED" in res["outcome"]


def test_wrong_window_voids():
    bad = copy.deepcopy(rows())
    for row in bad:
        if row["arm"] == "PB4Ca0nL":
            row["child"]["pool_window"] = 36
            break
    assert "pool window" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_wrong_budget_voids():
    bad = copy.deepcopy(rows())
    for row in bad:
        if row["arm"] == "PB12Ca0nLt":
            row["child"]["pool_budget"] = 4 << 20
            break
    assert "pool budget/floor" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_missing_block_sizes_void():
    bad = copy.deepcopy(rows())
    for row in bad:
        if row["arm"] == "PB12Ca0nLt":
            row["child"]["block_sizes"] = row["child"]["block_sizes"][:-1]
            break
    assert "block sizes" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_reads_and_writes_reported_apart():
    res = ph.score(rows(gb=GB | {"PB12Ca0nL": 3.2}), PROV, smoke=False)
    v = res["summary"]["verdict"]["PB12Ca0nL"]
    assert v["reads_diff"][0] > 0 and v["writes_diff"][0] > 0


def test_schedule_is_complete_and_seeded():
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
