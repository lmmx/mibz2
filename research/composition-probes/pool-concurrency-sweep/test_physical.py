"""Scorer tests for the pool concurrency sweep (synthetic rows; no decoding)."""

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


def timeline(wall_ms, hold_ms, active, workers):
    """`workers` workers decode 40 blocks, one starting every 1/42 of the wall, each decode long
    enough that `active` decode at once on average; each finished block waits `hold_ms`."""
    wall = int(wall_ms * MS)
    per = wall // (BLOCKS + 2)
    dur = int(active * wall / BLOCKS)
    ws = {w: [[0, "ThreadStart", -1, 0, 0]] for w in range(workers)}
    main = [[0, "ThreadStart", -1, 0, 0]]
    for b in range(BLOCKS):
        w = b % workers
        t = b * per
        end = t + 3 + dur
        ws[w] += [[t, "SlotWait", -1, -1, -1], [t + 1, "SlotGot", b, -1, -1], [t + 2, "JobGot", b, -1, -1],
                  [t + 3, "DecodeStart", b, 0, 0], [end, "DecodeEnd", b, 1, 0], [end + 1, "Ready", b, -1, -1]]
        main += [[t, "ReadWait", -1, -1, -1], [end + 1 + int(hold_ms * MS), "Taken", b, -1, -1]]
    for w in ws:
        ws[w].append([wall, "ThreadEnd", -1, 0, 0])
    main.append([wall, "ThreadEnd", -1, 0, 0])
    return [{"name": f"pool-{w}", "marks": m} for w, m in ws.items()] + [{"name": "main", "marks": main}]


def child(arm, wall, hold_ms, active, decode_ms):
    traced = arm in ph.TRACED
    workers, window, limit = ph.pool_of(arm, 10)
    # (a traced arm's wall is set so that its decode core-ms come out as `decode_ms`)
    if traced:
        wall = decode_ms / active / 1e3
    return {
        "termination": "success", "hash": HASH, "out": ph.DECODED_BYTES, "wall": wall,
        "threads": 8, "window": 32, "lazy": True, "service": False, "pipelined": False, "blocks": BLOCKS,
        "crossing": {"walk": "codes", "record_traced": 233, "record_refused": 0, "store_bytes": 1,
                     "supplied": 932, "missing": 0, "bad": 0, "grown_bytes": 0, "grow_ns": 0},
        "c_record": {"walk_lanes": 932},
        "c_timed": {"replay_lanes": 932, "replay_fallback": 0, "constructed": 0, "replay_walk_ns": 1,
                    "replay_edge_copy_ns": 1, "replay_edge_copy_bytes": 0},
        "copied_bytes": 0, "per_pass": False,
        "timed_path": f"pool({workers} workers + delivering thread)",
        "layout": f"pool: {workers} workers ...",
        "candidates": BLOCKS,
        "pool_window": window, "pool_workers": workers, "byte_limit": limit,
        "block_sizes": sizes() if traced else [],
        "traced": traced,
        "timeline": timeline(wall * 1e3, hold_ms, active, workers) if traced else None,
        "pool_stats": [2, BLOCKS - 2, 1_000_000, 0, BLOCKS, 0, 12, 6_000_000, 0, 2, 2_000_000] if traced else [0] * 11,
    }


CTL = ph.CONTROL + "t"
SWEEP_T = tuple(a + "t" for a in ph.SWEEP)
WALL = {a: 0.1000 for a in ph.ARMS} | {a + "t": 0.1015 for a in ph.UNTRACED_POOL}
GB = {a: 2.6 for a in ph.ARMS}
# the sweep's concurrency: three quarters of its workers decoding at once
ACTIVE = {a + "t": 0.75 * k for a, (k, _) in zip(ph.SWEEP, ph.SWEEP_POINTS)} | {CTL: 7.0}
# decode core-ms on a line, 400 + 50 a core-ms; the control on it unless a test moves it
LINE = {a: 400 + 50 * v for a, v in ACTIVE.items()}
# waiting: the sweep small, the control large (each block is 21 MB in these rows)
HOLD = {a: 0.01 for a in SWEEP_T} | {CTL: 0.1}


def rows(walls=WALL, gb=GB, hold=HOLD, active=ACTIVE, dec=LINE):
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            half = gb[arm] * k * 1e9 / 2 / 2**20
            out.append({
                "round": r, "position": pos, "arm": arm, "temp_c_before": 60.0, "rc": 0, "timed_out": False,
                "user_s": 1.0, "sys_s": 0.1, "maxrss_kib": 1000,
                "child": child(arm, walls[arm] * k, hold.get(arm, 0), active.get(arm, 1.0), dec.get(arm, 1.0) * k),
                "imc": {e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0} for e in ph.IMC_EVENTS},
                "imc_idle": {"seconds": 0.25, "rate_bps": 1e8,
                             "event_rate_bps": {e: 5e7 for e in ph.IMC_EVENTS}},
                "clock": {"cycles": 4.91e9, "ref-cycles": 3.7e9},
            })
    return out


def test_synthetic_rows_measure_what_they_set():
    res = ph.score(rows(), PROV, smoke=False)
    pts = res["summary"]["curve"]["points"]
    assert abs(pts["PK8M10Ca0nLt"]["active"] - 6.0) < 0.05, pts["PK8M10Ca0nLt"]
    assert abs(pts["PK8M10Ca0nLt"]["decode_ns"] / 1e6 - 700) < 5, pts["PK8M10Ca0nLt"]
    assert pts[CTL]["waiting_bytes"] > 2 * pts["PK9M10Ca0nLt"]["waiting_bytes"]


def test_concurrency_accounts_for_the_default():
    """The default sits on the small-waiting line: concurrency raises cost, waiting adds none."""
    res = ph.score(rows(), PROV, smoke=False)
    out, cv = res["outcome"], res["summary"]["curve"]
    assert out.startswith("VALID: CURVE: CONCURRENCY-RAISES-COST"), out
    assert "OPERATING POINT: CONCURRENCY-ACCOUNTS" in out, out
    assert abs(cv["slope_ns"][0] / 1e6 - 50) < 2, cv["slope_ns"]
    assert sorted(cv["held"]) == sorted(SWEEP_T)


def test_waiting_adds_cost_at_the_default():
    res = ph.score(rows(dec=LINE | {CTL: LINE[CTL] + 100}), PROV, smoke=False)
    cv = res["summary"]["curve"]
    assert cv["split"] == "WAITING-ADDS-COST", res["outcome"]
    assert abs(cv["excess_ns"][0] / 1e6 - 100) < 5


def test_sweep_costs_more():
    res = ph.score(rows(dec=LINE | {CTL: LINE[CTL] - 100}), PROV, smoke=False)
    assert res["summary"]["curve"]["split"] == "SWEEP-COSTS-MORE", res["outcome"]


def test_flat_curve():
    flat = LINE | {a: 650.0 for a in SWEEP_T}
    res = ph.score(rows(dec=flat), PROV, smoke=False)
    assert res["summary"]["curve"]["outcome"] == "CONCURRENCY-DOES-NOT-RAISE-COST", res["outcome"]


def test_out_of_range_is_not_scored():
    """The default's concurrency beyond the held arms' highest (6.75, 5% allowed) is not split."""
    res = ph.score(rows(active=ACTIVE | {CTL: 7.5}), PROV, smoke=False)
    cv = res["summary"]["curve"]
    assert cv["split"] == "OUT-OF-RANGE" and not cv["in_range"], res["outcome"]
    assert cv["outcome"] == "CONCURRENCY-RAISES-COST"


def test_arms_that_do_not_hold_waiting_leave_the_curve():
    res = ph.score(rows(hold=HOLD | {"PK9M10Ca0nLt": 0.08}), PROV, smoke=False)
    cv = res["summary"]["curve"]
    assert cv["not_held"] == ["PK9M10Ca0nLt"] and len(cv["held"]) == 7


def test_waiting_not_held():
    res = ph.score(rows(hold={a: 0.1 for a in HOLD}), PROV, smoke=False)
    assert "CURVE: INCONCLUSIVE-WAITING-NOT-HELD" in res["outcome"], res["outcome"]


def test_concurrency_not_varied():
    narrow = ACTIVE | {a: 5.0 + 0.1 * i for i, a in enumerate(SWEEP_T)}
    res = ph.score(rows(active=narrow), PROV, smoke=False)
    assert "CURVE: INCONCLUSIVE-CONCURRENCY-NOT-VARIED" in res["outcome"], res["outcome"]


def test_wall_and_traffic_against_the_default():
    res = ph.score(rows(walls=WALL | {"PK9M10Ca0nL": 0.095}, gb=GB | {"PK4M10Ca0nL": 1.2}), PROV, smoke=False)
    v = res["summary"]["verdict"]
    assert v["PK9M10Ca0nL"]["wall"] == "FASTER" and abs(v["PK9M10Ca0nL"]["ms_moved"] - 5.0) < 0.5
    assert v["PK4M10Ca0nL"]["bytes"] == "LESS-TRAFFIC"
    assert v["PK4M10Ca0nL"]["reads_diff"][0] < 0 and v["PK4M10Ca0nL"]["writes_diff"][0] < 0


def test_wrong_pool_voids():
    for field, value in (("pool_workers", 9), ("byte_limit", None), ("pool_window", 36)):
        bad = copy.deepcopy(rows())
        for row in bad:
            if row["arm"] == "PK6M10Ca0nL":
                row["child"][field] = value
                break
        out = ph.score(bad, PROV, smoke=False)["outcome"]
        assert out.startswith("VOID") and "pool window/workers/limit" in out, (field, out)


def test_missing_block_sizes_void():
    bad = copy.deepcopy(rows())
    for row in bad:
        if row["arm"] == "PK9M05Ca0nLt":
            row["child"]["block_sizes"] = row["child"]["block_sizes"][:-1]
            break
    assert "block sizes" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_pool_of_matches_the_child():
    assert ph.pool_of("PCa0nL", 10) == (9, 36, None)
    assert ph.pool_of("PK4M10Ca0nLt", 10) == (4, 72, 1_048_576)
    assert ph.pool_of("PK9M05Ca0nL", 10) == (9, 72, 524_288)
    assert len(ph.ARMS) == 18 and len(ph.TRACED) == 9


def test_schedule_is_complete_and_seeded():
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
