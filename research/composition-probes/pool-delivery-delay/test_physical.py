"""Scorer tests for the pool delivery-delay test (synthetic rows; no decoding)."""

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
        # (busy for 0.9 of the slot whatever `dec`: reading fills what decoding leaves)
        end = t + 3 + int(per * 0.9)
        ds = end - int(per * dec)
        ws[w] += [[t, "SlotWait", -1, -1, -1], [t + 1, "SlotGot", b, -1, -1], [t + 2, "JobGot", b, -1, -1],
                  [ds, "DecodeStart", b, 0, 0], [end, "DecodeEnd", b, 1, 0], [end + 1, "Ready", b, -1, -1]]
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
        "delay_ns": -1 if ph.delay_of(arm) is None else ph.delay_of(arm),
        "seed_buffers": 0 if ph.delay_of(arm) is None else ph.SEED_BUFFERS,
        "admission": "delivery" if ph.delay_of(arm) is None else "frontier",
        "block_sizes": sizes() if traced else [],
        "traced": traced,
        "timeline": timeline(wall * 1e3, hold_ms, dec) if traced else None,
        "pool_stats": [2, BLOCKS - 2, 1_000_000, 0, BLOCKS, 0, 12, 6_000_000, 0, 2, 2_000_000] if traced else [0] * 11,
    }


WALL = {a: 0.1000 for a in ph.ARMS} | {a + "t": 0.1015 for a in ph.UNTRACED_POOL}
GB = {a: 2.6 for a in ph.ARMS}
# each traced arm's finished blocks wait the control's 0.5 ms plus its delay
HOLD = {a: 0.5 + (ph.delay_of(a) or 0) / 1e6 for a in ph.TRACED}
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


def test_waiting_raises_decode():
    """A delay holds concurrency, raises what waits, and each block decodes slower."""
    res = ph.score(rows(gb=GB | {"PD1000Ca0nL": 3.2}, dec=DEC | {"PD1000Ca0nLt": 0.52, "PD2500Ca0nLt": 0.52}),
                   PROV, smoke=False)
    out = res["outcome"]
    assert out.startswith("VALID:"), out
    assert "TEST B: WAITING-RAISES-DECODE" in out, out
    tb = res["summary"]["test_b"]
    assert tb["qualifying"] == ["PD250Ca0nL", "PD1000Ca0nL", "PD2500Ca0nL"]
    assert tb["local_arm"] == "PD250Ca0nL"
    assert tb["more_traffic"] == ["PD1000Ca0nL"]
    assert tb["arms"]["PD1000Ca0nL"]["slope_ns_per_mb"][0] > 0


def test_decode_unmoved_bounds_removal():
    res = ph.score(rows(), PROV, smoke=False)
    out = res["outcome"]
    assert "TEST B: DECODE-UNMOVED" in out, out
    assert "AT THE DEFAULT: REMOVAL-UNDER-1MS" in out, out


def test_removal_worth_a_millisecond():
    """A steep local slope projects more than one ms of wall from removing the control's waiting."""
    res = ph.score(rows(dec=DEC | {"PD250Ca0nLt": 0.6}), PROV, smoke=False)
    assert "AT THE DEFAULT: REMOVAL-WORTH-1MS" in res["outcome"], res["outcome"]


def test_throttled_delay_is_untested():
    """A delay that idles the decoders does not hold concurrency: nothing qualifies there."""
    d = DEC | {a: 0.3 for a in ("PD250Ca0nLt", "PD1000Ca0nLt", "PD2500Ca0nLt")}
    res = ph.score(rows(dec=d), PROV, smoke=False)
    assert "TEST B: UNTESTED" in res["outcome"], res["outcome"]
    assert res["summary"]["test_b"]["arms"]["PD250Ca0nL"]["concurrency_held"] is False


def test_slower_decode_with_admission_held_still_qualifies():
    """Active decoders up by more than 5% only because decodes lengthened (busy workers held)."""
    res = ph.score(rows(dec=DEC | {"PD2500Ca0nLt": 0.6}), PROV, smoke=False)
    a = res["summary"]["test_b"]["arms"]["PD2500Ca0nL"]
    assert a["active_decoders_rel"] > 0.05 and a["concurrency_held"], a


def test_unrealised_delay_is_untested():
    res = ph.score(rows(hold={a: 0.5 for a in ph.TRACED}), PROV, smoke=False)
    assert "TEST B: UNTESTED" in res["outcome"], res["outcome"]


def test_fresh_allocation_is_not_clean():
    bad = rows()
    for row in bad:
        if row["arm"] == "PD250Ca0nLt":
            row["child"]["pool_stats"][2] = 50_000_000
    res = ph.score(bad, PROV, smoke=False)
    assert res["summary"]["test_b"]["arms"]["PD250Ca0nL"]["clean"] is False
    assert res["summary"]["test_b"]["local_arm"] == "PD1000Ca0nL"


def test_wall_less_delay():
    res = ph.score(rows(walls=WALL | {"PD2500Ca0nL": 0.1025}), PROV, smoke=False)
    v = res["summary"]["verdict"]["PD2500Ca0nL"]
    assert v["wall"] == "SLOWER" and v["wall_less_delay"] == "WALL-UNRESOLVED", v


def test_wrong_delay_voids():
    bad = copy.deepcopy(rows())
    for row in bad:
        if row["arm"] == "PD1000Ca0nL":
            row["child"]["delay_ns"] = 250_000
            break
    assert "delay, seed and admission" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_missing_block_sizes_void():
    bad = copy.deepcopy(rows())
    for row in bad:
        if row["arm"] == "PD2500Ca0nLt":
            row["child"]["block_sizes"] = row["child"]["block_sizes"][:-1]
            break
    assert "block sizes" in ph.score(bad, PROV, smoke=False)["outcome"]


def test_schedule_is_complete_and_seeded():
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
