"""Scorer tests for the frozen i9 interval-cut consumer replication (synthetic rows only)."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import physical as ph  # noqa: E402

L = 233


def prov(**kw):
    p = {
        "corpus_sha256": ph.CORPUS_SHA256,
        "output_sha256": ph.OUTPUT_SHA256,
        "output_bytes": ph.OUTPUT_BYTES,
        "measurement_s": 60.0,
    }
    p.update(kw)
    return p


def rows(
    walk, *, lanes=L, subst=L - 1, fallback=0, threads=ph.THREADS, reps=ph.REPS, pairs=ph.PAIRS
):
    """walk(pair, arm, rep) -> replay_walk_ns."""
    out = []
    for p in range(pairs):
        for arm in ph.ARMS:
            for rep in range(reps):
                out.append(
                    {
                        "pair": p,
                        "arm": arm,
                        "rep": rep,
                        "threads": threads,
                        "wall_ns": 100_000_000,
                        "replay_walk_ns": walk(p, arm, rep),
                        "replay_edge_copy_ns": 1,
                        "replay_lanes": lanes,
                        "replay_fallback": fallback,
                        "substituted": 0 if arm == "open" else subst,
                        "record_admitted": lanes,
                        "record_construct_admitted_ns": 1_120_000 * lanes,
                        "check_replay_lanes": lanes,
                        "check_replay_fallback": 0,
                    }
                )
    return out


def test_schedule_alternates():
    s = ph.schedule(4)
    assert s == [
        ["open", "residual"],
        ["residual", "open"],
        ["open", "residual"],
        ["residual", "open"],
    ]


def test_holds_at_twelve_of_sixteen():
    # Residual faster by 10 ms in pairs 0..11, slower by 1 ms in 12..15; median rep chosen.
    def walk(p, arm, rep):
        base_ns = 150_000_000 + rep * 1_000_000
        if arm == "residual":
            return base_ns - (10_000_000 if p < 12 else -1_000_000)
        return base_ns

    s = ph.score(rows(walk), prov(), smoke=False)
    assert s["verdict"] == "HOLDS", s
    assert s["wins"] == 12
    assert abs(s["g_ms"] - 10.0) < 1e-9
    assert abs(s["C0_per_block_us"] - 1120.0) < 1e-9


def test_eleven_of_sixteen_is_no_budget():
    def walk(p, arm, rep):
        if arm == "residual":
            return 140_000_000 if p < 11 else 160_000_000
        return 150_000_000

    s = ph.score(rows(walk), prov(), smoke=False)
    assert s["verdict"] == "NO BUDGET" and s["wins"] == 11


def test_median_rep_not_mean():
    # One huge outlier rep in every residual process must not change E.
    def walk(p, arm, rep):
        if arm == "residual":
            return 10**12 if rep == 4 else 140_000_000
        return 150_000_000

    s = ph.score(rows(walk), prov(), smoke=False)
    assert s["verdict"] == "HOLDS" and abs(s["g_ms"] - 10.0) < 1e-9


def flat(p, arm, rep):
    return 150_000_000 if arm == "open" else 140_000_000


def test_invalid_on_fallback():
    assert ph.score(rows(flat, fallback=1), prov(), smoke=False)["verdict"] == "INVALID"


def test_invalid_on_route_change():
    assert ph.score(rows(flat, lanes=150, subst=149), prov(), smoke=False)["verdict"] == "INVALID"


def test_invalid_on_low_substitution():
    assert ph.score(rows(flat, subst=L - 3), prov(), smoke=False)["verdict"] == "INVALID"


def test_invalid_on_missing_process():
    r = [x for x in rows(flat) if not (x["pair"] == 3 and x["arm"] == "residual")]
    assert ph.score(r, prov(), smoke=False)["verdict"] == "INVALID"


def test_invalid_on_wrong_threads_or_reps():
    assert ph.score(rows(flat, threads=8), prov(), smoke=False)["verdict"] == "INVALID"
    assert ph.score(rows(flat, reps=3), prov(), smoke=False)["verdict"] == "INVALID"


def test_invalid_on_provenance():
    assert ph.score(rows(flat), prov(output_sha256="0" * 64), smoke=False)["verdict"] == "INVALID"
    assert ph.score(rows(flat), prov(measurement_s=901.0), smoke=False)["verdict"] == "INVALID"


def test_sign_p():
    assert abs(ph.sign_p(12, 16) - 2517 / 65536) < 1e-12
    assert abs(ph.sign_p(7, 9) - 46 / 512) < 1e-12
