"""Scorer tests for kappa in the fully real pool (synthetic rows; no decoding)."""

import copy
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

PROV = {
    "rounds": 12,
    "reps": 3,
    "threads": 10,
    "workers": 9,
    "reference": {"out": ph.DECODED_BYTES},
}
ADM = 932


def rep(arm, wall, total):
    """One synthetic rep line, as the harness prints it."""
    replayed = arm != "PRL"
    paid = arm in ph.PAID
    built = (not replayed) or paid
    return {
        "arm": arm,
        "rep": 0,
        "threads": 10,
        "workers": 9,
        "paid": paid,
        "wall_ns": wall,
        "cpu_ns": total + (600_000_000 if built else 0) + 1_000_000_000,
        "out": ph.DECODED_BYTES,
        "blocks": 1724,
        "candidates": 1724,
        "walk_ns": 0 if replayed else total,
        "walk_lanes": 0 if replayed else ADM,
        "walk_fallback": 0,
        "construct_admitted": ADM if built else 0,
        "construct_admitted_ns": 600_000_000 if built else 0,
        "construct_refused": 0,
        "construct_refused_ns": 0,
        "replay_walk_ns": total - 10 if replayed else 0,
        "replay_edge_copy_ns": 10 if replayed else 0,
        "replay_edge_copy_bytes": 1 if replayed else 0,
        "replay_lanes": ADM if replayed else 0,
        "replay_fallback": 0,
        "substituted": 928 if arm in ph.RESIDUAL_TABLE else 0,
        "record_admitted": ADM,
        "record_construct_admitted_ns": 600_000_000,
        "record_walk_ns": 1,
        "record_walk_lanes": ADM,
        "check_replay_lanes": ADM if replayed else 0,
        "check_replay_fallback": 0,
        "check_walk_lanes": 0 if replayed else ADM,
        "check_construct_admitted": ADM if built else 0,
    }


BASE = {
    "PRL": (160e6, 500e6),
    "POc": (162e6, 540e6),
    "PRc": (150e6, 410e6),
    "PO": (100e6, 540e6),
    "PR": (99e6, 410e6),
}


def rows(walls=None, noise=None):
    """A complete valid grid in the registered order; each process's reps vary around its value."""
    walls = walls or {}
    out = []
    for r, pos, arm in ph.schedule(12):
        wall, total = BASE[arm]
        wall = walls.get(arm, [wall] * 12)[r]
        if noise and arm in noise:
            wall += noise[arm][r]
        reps = [rep(arm, int(wall + d), int(total + d)) for d in (5, -5, 0)]
        out.append(
            {
                "round": r,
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


def test_schedule_covers_every_arm_each_round():
    """Each round runs every arm once, in a seeded order."""
    s = ph.schedule(3)
    assert len(s) == 15
    for r in range(3):
        assert sorted(a for rr, _, a in s if rr == r) == sorted(ph.ARMS)
    assert s == ph.schedule(3)


def test_converts():
    """A 12 ms saving of 130 ms walk+copy is kappa 0.092 >= 0.083: CONVERTS."""
    res = ph.score(rows(noise={"PRc": [(-1) ** i * 1e5 for i in range(12)]}), PROV, smoke=False)
    assert res["outcome"].startswith("VALID: paid CONVERTS"), res["outcome"]
    c = res["summary"]["cells"]["paid"]
    assert abs(c["kappa"] - 12 / 130) < 1e-6
    assert c["rounds_residual_wall_faster"] == 12
    # construction and other work identical in both arms: no contention difference
    assert c["contention_construct_ms"][0] == 0
    assert c["contention_other_cpu_ms"][0] == 0


def test_partial_masked_reverses():
    """Small, noisy and negative savings classify as registered."""
    noise = {a: [(-1) ** i * 1e5 for i in range(12)] for a in ("PRc", "PR")}
    res = ph.score(rows({"PRc": [160e6] * 12}, noise), PROV, smoke=False)
    assert res["summary"]["cells"]["paid"]["class"] == "PARTIAL", res["outcome"]
    big = {"PRc": [(-1) ** i * 2e7 for i in range(12)]}
    res = ph.score(rows({"PRc": [161e6] * 12}, big), PROV, smoke=False)
    assert res["summary"]["cells"]["paid"]["class"] == "MASKED", res["outcome"]
    res = ph.score(rows({"PRc": [170e6] * 12}, noise), PROV, smoke=False)
    assert res["summary"]["cells"]["paid"]["class"] == "REVERSES", res["outcome"]
    # supplied cell: 1 ms of 130 ms
    assert res["summary"]["cells"]["supplied"]["class"] == "PARTIAL"


def test_no_walk_saving():
    """Kappa is undefined when the residual walks no less."""
    assert ph.classify(float("nan"), 1, 2, 0, 9) == "NO-WALK-SAVING"


def test_void_checks():
    """Each frozen VOID check voids."""
    base = rows()
    idx = {(row["round"], row["arm"]): i for i, row in enumerate(base)}

    def mutate(arm, f):
        r = copy.deepcopy(base)
        f(r[idx[(0, arm)]])
        return r

    cases = []
    r = copy.deepcopy(base)
    r.pop()
    cases.append(r)
    cases.append(mutate("PRc", lambda row: row.update(rc=101)))
    cases.append(mutate("PO", lambda row: row["reps"].pop()))
    cases.append(mutate("POc", lambda row: row["reps"][1].update(replay_fallback=1)))
    cases.append(mutate("PO", lambda row: row["reps"][0].update(substituted=3)))
    cases.append(mutate("PR", lambda row: row["reps"][0].update(substituted=800)))
    cases.append(mutate("PRc", lambda row: row["reps"][2].update(replay_lanes=931)))
    cases.append(mutate("PRc", lambda row: row["reps"][2].update(construct_admitted=900)))
    cases.append(mutate("PR", lambda row: row["reps"][2].update(construct_admitted=5)))
    cases.append(mutate("PR", lambda row: row["reps"][2].update(walk_lanes=1)))
    cases.append(mutate("PRL", lambda row: row["reps"][0].update(replay_lanes=3)))
    cases.append(mutate("PRL", lambda row: row["reps"][0].update(walk_lanes=900)))
    cases.append(mutate("POc", lambda row: row["reps"][0].update(paid=False)))
    cases.append(mutate("POc", lambda row: row["reps"][0].update(candidates=1725)))
    r = copy.deepcopy(base)
    for row in r:
        for x in row["reps"]:
            if row["arm"] != "PRL":
                x["replay_lanes"] = x["check_replay_lanes"] = 900
    cases.append(r)
    for c in cases:
        assert ph.score(c, PROV, smoke=False)["outcome"].startswith("VOID"), c


def test_residual_builder_is_the_emitter_consumers_verbatim():
    """The copied residual builder equals the emitter consumer harness's, byte for byte."""
    root = HERE.parents[2]
    src = (
        root / "research/synthesis/interval-cut-emitter-consumer/harness/src/main.rs"
    ).read_text()
    ours = (HERE / "harness/src/main.rs").read_text()

    def part(text):
        return text[
            text.index("const INLINE: usize = 16;") : text.index("fn decode(data")
            if "fn decode(data" in text
            else text.index("const ARMS")
        ]

    assert part(src) == part(ours)
    assert re.search(r"set_substitute\(if residual_arm \{ Some\(residual\) \}", ours)
