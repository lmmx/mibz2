"""Scorer tests for the combined-dose contention-competitor test (synthetic rows; no decoding)."""

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
BLOCKS = 36
ROUNDS = 12
CELLS = ph.cells(ph.PASSES)
PROV = {
    "rounds": ROUNDS,
    "threads": 10,
    "reference": {"sha256": HASH, "out": ph.DECODED_BYTES},
    "cells": list(CELLS),
    "passes": list(ph.PASSES),
}
EXTRA = {
    ph.POOLW9: 0.0,
    ph.CAP6: 0.0,
    ph.READ_WRITE: 0.0,
    ph.CAP6_WRITE: 0.0,
    ph.POOL9: 400e6,
}


def window(values, ns=1_000_000, windows=1):
    """Build one synthetic counter window."""
    return {
        "values": [int(v) for v in values],
        "enabled": int(ns),
        "running": int(ns),
        "windows": windows,
        "mux": 0,
    }


def worker_parts(p, extra, k, r, pf_scale=1.0, l2_scale=1.0, demand_mult=1.0):
    """Build synthetic per-part counts for one pool worker."""
    jit = 1 + (r % 3) * 0.001
    base = 50e6 * k / 4 * jit
    stall = base * 0.05 + extra
    if p == "H1":
        inv = [base + extra, base * 2, base * 0.5 + extra, base * 0.2 + extra, stall]
    elif p == "H2":
        inv = [base, base * 2, 1e5 * k, 2e5 * k * l2_scale, 1e5 * k]
    else:
        # base demand L3 miss ~ 3e3 lines/block = 192 KB/block
        inv = [base, base * 2, 2.5e5 * k * l2_scale, 3e5 * k * pf_scale, 3e3 * k * demand_mult]
    small = [base / 4, base / 2, 1000, 1000, 10]
    return {
        "other": window([1000] * 5, windows=k),
        "read": window(small, windows=k),
        "front": window(small, windows=k),
        "invert": window(inv, ns=base / 4, windows=k),
        "finish": window(small, windows=k),
    }


def child(
    arm,
    p,
    r,
    extra=None,
    pf=None,
    l2=None,
    demand=None,
    rates=None,
    cap_llc=None,
    write_llc=1.9,
    wall_override=None,
):
    """Build one synthetic child JSON payload for an arm, pass, and round."""
    extra = EXTRA if extra is None else extra
    default_demand = {ph.POOL9: 7.0}
    if demand:
        default_demand.update(demand)
    n = ph.workers_of(arm, 10)
    per = [BLOCKS // n + (i < BLOCKS % n) for i in range(n)]
    threads = []
    for i, k in enumerate(per):
        threads.append(
            {
                "name": f"pool-{i}",
                "marks": 3 * k,
                "span_ns": 1,
                "parts": worker_parts(
                    p,
                    extra[arm] / n,
                    k,
                    r,
                    (pf or {}).get(arm, 1.0),
                    (l2 or {}).get(arm, 1.0),
                    default_demand.get(arm, 1.0),
                ),
            }
        )
    zero = window([0] * 5, ns=0, windows=0)
    threads.append(
        {
            "name": "main",
            "marks": 2,
            "span_ns": 1,
            "parts": {
                "other": window([1000] * 5),
                "read": zero,
                "front": zero,
                "invert": zero,
                "finish": zero,
            },
        }
    )
    ag = None
    if arm in ph.AGGRESSOR_ARMS:
        _, _, comps = ph.AGGRESSOR_ARMS[arm]
        ag = []
        for cls in comps:
            n_t, size, bps = ph.COMPONENT_DOSE[cls]
            rate = (rates or {}).get((arm, cls), 1.0)
            done = [int(bps * 0.15 * rate)] * n_t
            if cls == "cap":
                llc_share = (cap_llc or {}).get(arm, 0.04)
            elif cls == "write":
                llc_share = write_llc
            else:
                llc_share = 1.05
            for k in range(n_t):
                threads.append(
                    {
                        "name": f"aggr-{cls}-{k}",
                        "marks": 2,
                        "span_ns": 1,
                        "parts": {
                            "other": window(
                                [1e6, 1e6, llc_share * done[k] / 64 if p == "H2" else 0, 0, 0]
                            ),
                            "read": zero,
                            "front": zero,
                            "invert": zero,
                            "finish": zero,
                        },
                    }
                )
            ag.append(
                {
                    "class": cls,
                    "threads": n_t,
                    "bytes_per_thread": size,
                    "rate_bps": bps,
                    "done_bytes": done,
                    "ns": [150_000_000] * n_t,
                }
            )
    events = ph.EVENTS[p]
    w = (wall_override or {}).get(arm, 0.15 if arm != ph.POOL9 else 0.10)
    return {
        "arm": arm,
        "factors": "C",
        "termination": "success",
        "hash": HASH,
        "out": ph.DECODED_BYTES,
        "wall": w,
        "threads": 9,
        "window": 0,
        "lazy": False,
        "service": False,
        "pipelined": False,
        "blocks": BLOCKS,
        "crossing": {"walk": "codes", "missing": 0, "bad": 0, "record_refused": 0, "supplied": 20},
        "c_record": {"walk_lanes": 20},
        "c_timed": {
            "replay_lanes": 20,
            "constructed": 0,
            "replay_fallback": 0,
            "replay_edge_copy_bytes": 0,
        },
        "timed_path": f"pool({n} workers + delivering thread)",
        "pool_window": ph.window_of(arm, n),
        "candidates": BLOCKS,
        "traced": False,
        "per_pass": False,
        "copied_bytes": 0,
        "parts": {"pass": p, "events": list(events), "threads": threads, "errors": []},
        "aggressor": ag,
    }


def rows(mutate=None, **kw):
    """Generate a full 12-round x 15-cell synthetic dataset."""
    out = []
    for r in range(ROUNDS):
        for c in CELLS:
            a, p = ph.split(c)
            row = {
                "round": r,
                "cell": c,
                "arm": a,
                "pass": p,
                "rc": 0,
                "timed_out": False,
                "temp_c_before": 40.0,
                "imc": None,
                "imc_idle": None,
                "child": child(a, p, r, **kw),
            }
            if mutate:
                mutate(row)
            out.append(row)
    return out


def test_cells_window_and_threads():
    """Verify the 15-cell grid, pool windows, and per-component thread names."""
    assert len(CELLS) == 15
    assert ph.window_of(ph.CAP6, 9) == 9
    assert ph.window_of(ph.CAP6_WRITE, 9) == 9
    assert ph.window_of(ph.READ_WRITE, 9) == 9
    assert ph.window_of(ph.POOL9, 9) == 36
    assert ph.expected_aggressor_threads(ph.CAP6) == ["aggr-cap-0", "aggr-cap-1"]
    assert ph.expected_aggressor_threads(ph.CAP6_WRITE) == [
        "aggr-cap-0",
        "aggr-cap-1",
        "aggr-write-0",
        "aggr-write-1",
    ]
    assert ph.expected_aggressor_threads(ph.READ_WRITE) == [
        "aggr-read-0",
        "aggr-read-1",
        "aggr-write-0",
        "aggr-write-1",
    ]


def test_cap6_write_reproduces_clean_with_both_signatures():
    """Verify clean CAP6+WRITE reproduction, BOTH-SIGNATURES, and paired contrasts."""
    extra = dict(EXTRA, **{ph.CAP6: 120e6, ph.READ_WRITE: 200e6, ph.CAP6_WRITE: 340e6})
    pf = {ph.POOL9: 0.78, ph.CAP6: 0.96, ph.READ_WRITE: 0.75, ph.CAP6_WRITE: 0.76}
    demand = {ph.CAP6: 3.5, ph.READ_WRITE: 2.0, ph.CAP6_WRITE: 5.5}
    # write_llc is 1.9 (streaming), cap_llc is 0.05 (resident): cap6+write must stay unflagged!
    res = ph.score(
        rows(extra=extra, pf=pf, demand=demand, cap_llc={ph.CAP6: 0.03, ph.CAP6_WRITE: 0.05}),
        PROV,
        smoke=False,
    )
    assert res["outcome"].startswith("VALID: COMBINED-COMPETITOR: CAP6+WRITE."), res["outcome"]
    cw = res["summary"]["arms"]["cap6+write"]
    assert cw["outcome"] == "REPRODUCES"
    assert cw["flags"] == []
    assert cw["signatures"] == "BOTH-SIGNATURES"
    assert cw["cap_llc_miss_share"] < ph.RESIDENT
    assert cw["component_llc_miss_shares"]["write"] > 1.0
    rw = res["summary"]["arms"]["read+write"]
    assert rw["outcome"] == "PARTIAL"
    assert rw["signatures"] == "PREFETCH-ONLY"
    contrasts = res["summary"]["contrasts"]
    assert contrasts["cap6+write_vs_read+write"]["class"] == "ABOVE"
    assert contrasts["cap6+write_vs_cap6"]["class"] == "ABOVE"


def test_cap_not_resident_flag_isolated_to_cap_component():
    """Verify CAP-NOT-RESIDENT fires only from aggr-cap-* LLC misses."""
    extra = dict(EXTRA, **{ph.CAP6_WRITE: 340e6})
    res = ph.score(
        rows(extra=extra, cap_llc={ph.CAP6: 0.04, ph.CAP6_WRITE: 0.35}),
        PROV,
        smoke=False,
    )
    cw = res["summary"]["arms"]["cap6+write"]
    assert cw["outcome"] == "REPRODUCES"
    assert "CAP-NOT-RESIDENT" in cw["flags"]
    assert res["outcome"].startswith("VALID: COMBINED-COMPETITOR-FLAGGED: CAP6+WRITE"), res[
        "outcome"
    ]
    assert "CAP-NOT-RESIDENT" not in res["summary"]["arms"]["cap6"]["flags"]


def test_unreproduced_below_70_percent_bar():
    """Verify arms under the 70% combined-dose bar classify as PARTIAL and UNREPRODUCED."""
    # 220e6 / 400e6 = 55% -> PARTIAL under the 70% combined-dose bar
    extra = dict(EXTRA, **{ph.CAP6: 100e6, ph.READ_WRITE: 220e6, ph.CAP6_WRITE: 240e6})
    res = ph.score(rows(extra=extra), PROV, smoke=False)
    assert res["summary"]["answer"] == "UNREPRODUCED"
    assert res["summary"]["arms"]["read+write"]["outcome"] == "PARTIAL"
    assert res["summary"]["arms"]["cap6+write"]["outcome"] == "PARTIAL"


def test_both_combined_arms_reproduce_names_largest_first():
    """Verify multiple clean reproducing arms list the largest share first."""
    extra = dict(EXTRA, **{ph.READ_WRITE: 300e6, ph.CAP6_WRITE: 360e6})
    res = ph.score(rows(extra=extra), PROV, smoke=False)
    assert res["summary"]["answer"] == "COMBINED-COMPETITOR: CAP6+WRITE (largest; also READ+WRITE)"


def test_gap_not_reproduced():
    """Verify GAP-NOT-REPRODUCED when default excess is zero."""
    res = ph.score(rows(extra=dict(EXTRA, **{ph.POOL9: 0.0})), PROV, smoke=False)
    assert "GAP-NOT-REPRODUCED" in res["outcome"]


def test_dose_short_l2_polluted_and_concurrency_shifted():
    """Verify DOSE-SHORT, L2-POLLUTED, and CONCURRENCY-SHIFTED flags."""
    extra = dict(EXTRA, **{ph.READ_WRITE: 320e6})
    res = ph.score(
        rows(
            extra=extra,
            rates={(ph.READ_WRITE, "read"): 0.85},
            l2={ph.READ_WRITE: 1.12},
            wall_override={ph.READ_WRITE: 0.25},
        ),
        PROV,
        smoke=False,
    )
    rw = res["summary"]["arms"]["read+write"]
    assert "DOSE-SHORT" in rw["flags"]
    assert "L2-POLLUTED" in rw["flags"]
    assert "CONCURRENCY-SHIFTED" in rw["flags"]
    assert res["outcome"].startswith("VALID: COMBINED-COMPETITOR-FLAGGED: READ+WRITE")


def test_void_on_missing_component_thread_wrong_spec_or_stray_aggressor():
    """Verify VOID on missing aggressor thread, wrong component rate, or stray aggressor."""

    def corrupt(row):
        if row["arm"] == ph.CAP6_WRITE and row["round"] == 2:
            row["child"]["parts"]["threads"] = [
                t for t in row["child"]["parts"]["threads"] if t["name"] != "aggr-cap-1"
            ]
        if row["arm"] == ph.READ_WRITE and row["round"] == 0:
            row["child"]["aggressor"][0]["rate_bps"] = 1.0
        if row["arm"] == ph.POOLW9 and row["round"] == 1:
            row["child"]["aggressor"] = [copy.deepcopy({"class": "cap"})]

    res = ph.score(rows(mutate=corrupt), PROV, smoke=False)
    msg = " ".join(res["problems"])
    assert res["outcome"].startswith("VOID:")
    assert "aggressor threads" in msg
    assert "aggressor component read mismatch" in msg
    assert "aggressors in an arm without them" in msg
