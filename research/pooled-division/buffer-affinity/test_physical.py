"""Scorer tests for writer-affine output recycling (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
PROV = {"rounds": 12, "reference": {"sha256": HASH, "out": ph.DECODED_BYTES}}


def child(arm, wall, other=1400, same=290):
    """One child's JSON for `arm`: affinity arms mostly reuse their own buffers."""
    workers, affine = ph.ARMS[arm]
    if affine:
        other, same = same, other
    stats = {
        "same_worker": same,
        "other_worker": other,
        "no_buffer": 4 * workers,
        "fallback": False,
    }
    return {
        "termination": "success",
        "workers": workers,
        "affinity": affine,
        "threads": 10,
        "wall": wall,
        "out": ph.DECODED_BYTES,
        "hash": HASH,
        "fold_ok": True,
        "timed": dict(stats),
        "check": dict(stats),
    }


def rows(walls, gb=None, temps=None):
    """A complete 12-round grid with the given walls, DRAM GB and temperatures."""
    out = []
    for r in range(12):
        for pos, arm in enumerate(ph.ARMS):
            k = 1 + 0.002 * ((r * 7 + pos) % 5 - 2)
            half = (gb or {}).get(arm, 2.6) * k * 1e9 / 2 / 2**20
            out.append(
                {
                    "round": r,
                    "position": pos,
                    "arm": arm,
                    "temp_c_before": (temps or {}).get(arm, 50.0),
                    "rc": 0,
                    "timed_out": False,
                    "user_s": 0.8,
                    "sys_s": 0.1,
                    "maxrss_kib": 1_000_000,
                    "imc": {
                        e: {"bytes": half * 2**20, "unit": "MiB", "enabled_pct": 100.0}
                        for e in ph.IMC_EVENTS
                    },
                    "clock": {"cycles": 4.5e9, "ref-cycles": 3.7e9},
                    "imc_idle": {"seconds": 0.25, "rate_bps": 0.0},
                    "child": child(arm, walls[arm] * k),
                }
            )
    return out


WALLS = {"L8": 0.100, "A8": 0.100, "L9": 0.100, "A9": 0.100}


def test_unresolved_when_equal():
    """Equal arms resolve nothing and the mechanism engages."""
    res = ph.score(rows(WALLS), PROV, smoke=False)
    v = res["summary"]["verdict"]
    assert res["outcome"].startswith("VALID")
    assert v["8"]["wall"] == "WALL-UNRESOLVED" and v["9"]["wall"] == "WALL-UNRESOLVED"
    assert v["8"]["bytes"] == "TRAFFIC-UNRESOLVED"
    assert not v["8"]["inert"] and not v["9"]["inert"]


def test_faster_and_less_traffic_per_worker_count():
    """Each worker count is classified on its own."""
    walls = dict(WALLS, A9=0.095)
    res = ph.score(rows(walls, gb={"A9": 2.2}), PROV, smoke=False)
    v = res["summary"]["verdict"]
    assert v["9"]["wall"] == "AFFINITY-FASTER" and v["9"]["bytes"] == "LESS-TRAFFIC"
    assert v["8"]["wall"] == "WALL-UNRESOLVED"


def test_slower_and_more_traffic():
    """A slower, heavier affinity arm is classified as such."""
    res = ph.score(rows(dict(WALLS, A8=0.105), gb={"A8": 3.0}), PROV, smoke=False)
    v = res["summary"]["verdict"]["8"]
    assert v["wall"] == "AFFINITY-SLOWER" and v["bytes"] == "MORE-TRAFFIC"


def test_void_on_wrong_output_fallback_and_grid():
    """Wrong bytes, fallback, a wrong arm or a short grid void the run."""
    rs = rows(WALLS)
    bad = copy.deepcopy(rs)
    bad[0]["child"]["hash"] = "0" * 64
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    bad = copy.deepcopy(rs)
    bad[1]["child"]["timed"]["fallback"] = True
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    bad = copy.deepcopy(rs)
    bad[2]["child"]["fold_ok"] = False
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    bad = copy.deepcopy(rs)
    bad[3]["child"]["workers"] = 7
    assert ph.score(bad, PROV, smoke=False)["outcome"].startswith("VOID")
    assert ph.score(rs[:-1], PROV, smoke=False)["outcome"].startswith("VOID")


def test_void_on_temperature_mismatch():
    """A candidate more than 5 C from its control voids the run."""
    res = ph.score(rows(WALLS, temps={"A8": 60.0}), PROV, smoke=False)
    assert res["outcome"].startswith("VOID")


def test_traffic_unmeasured_without_counters():
    """Without counters the bytes class is unmeasured."""
    rs = rows(WALLS)
    for r in rs:
        r["imc"] = None
    v = ph.score(rs, PROV, smoke=False)["summary"]["verdict"]
    assert v["8"]["bytes"] == "TRAFFIC-UNMEASURED"


def test_inert_flag_when_affinity_does_not_move_reuse():
    """Affinity that barely moves other-writer reuse is INERT."""
    rs = rows(WALLS)
    for r in rs:
        if ph.ARMS[r["arm"]][1]:
            r["child"]["timed"]["same_worker"], r["child"]["timed"]["other_worker"] = 400, 1290
    v = ph.score(rs, PROV, smoke=False)["summary"]["verdict"]
    assert v["8"]["inert"] and v["9"]["inert"]


def test_schedule_is_complete_and_seeded():
    """Every round has every arm, reproducibly."""
    s = ph.schedule(12)
    assert all(sorted(r) == sorted(ph.ARMS) for r in s)
    assert s == ph.schedule(12)
