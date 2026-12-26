#!/usr/bin/env python3
"""Disjoint phase bounds and the empty calibrations in the older direct first calls."""

from statistics import mean
import math
from ledger import V33, DATA, X, SHA_OUTPUT, BUILDS, bundle, check_grid, rows

PIN = "3c8918fa25d4f3e292e9a5483a77f58c06188464"
PASSES = ("core", "td_l1a", "td_l1b")


def check(row, name):
    assert row["mode"] == "10t_direct" and row["rep"] == 0 and row["sha256"] == SHA_OUTPUT
    assert (row["in_bytes"], row["out_bytes"]) == DATA[X][:2]
    t = 1000 * row["wall_s"]
    report = row["perf"]
    assert not report["errors"] and report["pass"] == name
    roles = report["roles"]
    assert set(roles) == {"main", "worker"}
    book = []
    for role, guards, places in [("main", 1, 1), ("worker", 18, 9)]:
        group = roles[role]
        assert group["threads"] == guards and group["empty_reads"] == 64 * guards
        k = group["empty_ns"] / 1e6
        stages = {key: item["ns"] / 1e6 for key, item in group["stages"].items()}
        assert all(v >= 0 for v in stages.values())
        m = stages.pop("magic_scan")
        o = stages.pop("other_overhead")
        b = sum(stages.values())
        x = places * t - b - m - o
        # Wall is printed to the nearest microsecond.
        assert 0 < k <= x + 0.001 * places
        book.append((m, b, o, x, k))
    (m0, b0, _, x0, k0), (mw, bw, _, xw, kw) = book
    M, B, O, U, K = [sum(parts) for parts in zip(*book, strict=True)]
    assert m0 > 0 and mw > 0 and b0 > 0 and bw > 0
    L = max(m0, mw / 9)
    D = max(b0, bw / 9)
    gap = t - B / 10
    bounded = (M / 10, L - M / 10, D - B / 10, t - L - D)
    measured = (M / 10, O / 10, K / 10, (U - K) / 10)
    for terms in (bounded, measured):
        assert min(terms) >= -0.001
        assert math.isclose(gap, sum(terms), abs_tol=1e-9)
    # Every part of the barrier that isn't useful scanning must fit in
    # [L−M/10,T−D−M/10]. This subtracts the service lower bound exactly once.
    return dict(
        T=t,
        Mc=m0,
        Mw=mw / 9,
        Bc=b0,
        Bw=bw / 9,
        scan_min=L,
        scan_max=t - D,
        scan_price=bounded[0],
        scan_spread=bounded[1],
        service_spread=bounded[2],
        unassigned=bounded[3],
        gap=gap,
        other=O / 10,
        cal=K / 10,
        uncovered=measured[3],
        scan_nonwork_max=t - D - M / 10,
        gap_after_scan_max=t - L - B / 10,
        caller_cal=k0,
        caller_rest=x0 - k0,
        workers_cal=kw,
        workers_rest=xw - kw,
    )


def main():
    d = bundle("stage-counters-i9", "20261219T092746", PIN)
    assert d["decoder-pin.txt"].decode().strip() == V33
    assert DATA[X][2] in d["corpus.sha256"].decode()
    assert SHA_OUTPUT == d["decoded-ref.sha256"].split()[0].decode()
    print("Instrumented historical direct calls, ms. Last four columns are worker-ms.")
    for layout in BUILDS:
        totals = []
        for name in PASSES:
            sample = rows(d, f"stage_counters/{layout}-10t_direct-{name}.jsonl")
            check_grid(sample, 7, "rep")
            (first,) = [r for r in sample if r["rep"] == 0]
            x = check(first, name)
            if not totals:
                print("layout pass", *x.keys())
            print(layout, name, *(f"{v:.6f}" for v in x.values()))
            totals.append(x)
        avg = {k: mean(y[k] for y in totals) for k in totals[0]}
        print(layout, "mean", *(f"{v:.6f}" for v in avg.values()))
        for label, ok in [
            ("all_callers_set_bound", all(v["Mc"] >= v["Mw"] for v in totals)),
            ("mean_scan_excess_0.9_to_1.5", 0.9 <= avg["scan_spread"] <= 1.5),
            ("mean_service_excess_lt_1", avg["service_spread"] < 1),
            ("mean_unassigned_7_to_9", 7 <= avg["unassigned"] <= 9),
            ("each_cal_lt_0.2", all(v["cal"] < 0.2 for v in totals)),
        ]:
            print(layout, label, ok)


if __name__ == "__main__":
    main()
