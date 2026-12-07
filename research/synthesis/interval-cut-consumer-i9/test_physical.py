"""Scorer tests for the interval-cut consumer i9 replication (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

PROV = {"pairs": 9, "reps": 3, "threads": 10}


def rep(arm, walk, sub=None):
    """One synthetic rep line, as the harness prints it."""
    return {
        "arm": arm,
        "rep": 0,
        "threads": 10,
        "wall_ns": walk // 2,
        "replay_walk_ns": walk,
        "replay_edge_copy_ns": 10,
        "replay_edge_copy_bytes": 1,
        "replay_lanes": 932,
        "replay_fallback": 0,
        "substituted": (0 if arm == ph.A else 928) if sub is None else sub,
        "record_admitted": 932,
        "record_construct_admitted_ns": 932_000_000,
        "record_walk_ns": 1,
        "check_replay_lanes": 932,
        "check_replay_fallback": 0,
    }


def rows(a_walks, b_walks):
    """A complete valid grid in the registered order; each process's reps vary around its walk."""
    out = []
    for p, pos, arm in ph.schedule(9):
        w = (a_walks if arm == ph.A else b_walks)[p]
        reps = [rep(arm, w + d) for d in (5, -5, 0)]
        out.append(
            {
                "pair": p,
                "position": pos,
                "arm": arm,
                "temp_c_before": 50.0,
                "rc": 0,
                "timed_out": False,
                "user_s": 1,
                "sys_s": 0,
                "maxrss_kib": 1,
                "reps": reps,
            }
        )
    return out


def test_schedule_alternates():
    """Pairs alternate A/B order."""
    s = ph.schedule(4)
    assert [a for _, _, a in s] == ["open", "residual", "residual", "open"] * 2


def test_replicates_at_seven_of_nine():
    """Seven wins with g > 0 replicate."""
    a = [1000] * 9
    b = [900] * 7 + [1100] * 2
    res = ph.score(rows(a, b), PROV, smoke=False)
    assert res["outcome"].startswith("VALID REPLICATES"), res["outcome"]
    assert res["summary"]["residual_faster_pairs"] == 7
    assert res["summary"]["g_ns"] == 100
    assert res["summary"]["c0_per_block_us"] == 1000.0


def test_six_of_nine_is_no_budget():
    """Six wins is no budget."""
    res = ph.score(rows([1000] * 9, [900] * 6 + [1100] * 3), PROV, smoke=False)
    assert res["outcome"].startswith("VALID NO BUDGET"), res["outcome"]


def test_median_rep_is_used():
    """An outlier rep does not move E."""
    r = rows([1000] * 9, [900] * 9)
    r[1]["reps"][0]["replay_walk_ns"] = 10**9  # one outlier rep does not move the median
    res = ph.score(r, PROV, smoke=False)
    assert res["summary"]["g_ns"] == 100


def test_void_checks():
    """Each frozen VOID check voids."""
    base = rows([1000] * 9, [900] * 9)
    cases = []
    r = copy.deepcopy(base)
    r.pop()
    cases.append(r)
    r = copy.deepcopy(base)
    r[0]["rc"] = 101
    cases.append(r)
    r = copy.deepcopy(base)
    r[0]["reps"].pop()
    cases.append(r)
    r = copy.deepcopy(base)
    r[0]["reps"][1]["replay_fallback"] = 1
    cases.append(r)
    r = copy.deepcopy(base)
    r[0]["reps"][0]["substituted"] = 3  # open arm substituting
    cases.append(r)
    r = copy.deepcopy(base)
    r[1]["reps"][0]["substituted"] = 800  # residual below 90%
    cases.append(r)
    r = copy.deepcopy(base)
    r[2]["reps"][0]["replay_lanes"] = 931
    cases.append(r)
    r = copy.deepcopy(base)
    for row in r:
        for x in row["reps"]:
            x["replay_lanes"] = x["check_replay_lanes"] = 900  # some admitted blocks not replayed
    cases.append(r)
    for c in cases:
        assert ph.score(c, PROV, smoke=False)["outcome"].startswith("VOID"), c
