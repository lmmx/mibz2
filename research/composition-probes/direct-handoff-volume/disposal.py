#!/usr/bin/env python3
"""Check the cost-map disposal convention against independent process capacities."""

from fractions import Fraction as F
import json
from pathlib import Path
from statistics import median

import barrier
import ledger
import observer
from observer import emit, decision
import roles

HERE = Path(__file__).resolve().parent
MAP = "research/cost-map/results/release-prices.json"
BASE = "935239c7f9eabd1a01b87fd8a29988d78bde0fb6"
MS = 1_000_000
PPM = F(50, 1_000_000)


def qr(seq):
    """Exact rational median for an odd or even number of observations."""
    return median(F(x) for x in seq)


def ms(ns):
    """Display elapsed or task durations in ms."""
    return F(ns, MS)


def allowance(data, config, layout, mode):
    """Reproduce the caller convention and check the first and later dispositions."""
    buckets = {key: [[], []] for key in ("ns", "en", "wall")}
    for name in barrier.PASSES:
        for row in ledger.rows(data, f"stage_counters/{layout}-{mode}-{name}.jsonl"):
            g = observer.priced(row, mode, name, config)
            o = row["perf"]["roles"]["main"]["stages"]["other_overhead"]
            group = int(row["rep"] != 0)
            buckets["ns"][group].append(o["ns"])
            buckets["en"][group].append(g["main", "O"]["en"])
            buckets["wall"][group].append(round(row["wall_s"] * 1e9))
    assert all(len(f) == 3 and len(t) == 18 for f, t in buckets.values())
    first, later = map(qr, buckets["wall"])
    elapsed, enabled = [qr(buckets[k][1]) - qr(buckets[k][0]) for k in ("ns", "en")]
    emit(
        "disposal",
        layout,
        mode,
        ms(first),
        ms(later),
        ms(elapsed),
        ms(enabled),
        ms(later - elapsed),
    )
    if layout == "default":
        before = json.loads(ledger.blob(BASE, MAP))["release_boundary"]
        assert before["source"] == "origin/evidence:stage-counters-i9/run-20261219T092751Z.tar.gz"
        entry = before[mode]
        for key, val in [
            ("release_ms_x4", elapsed),
            ("rep0_wall_ms_x4", first),
            ("wall_with_release_ms_x4", later),
            ("wall_call_only_ms_x4", later - elapsed),
        ]:
            # The source table rounds each float to the nearest microsecond.
            assert abs(F(str(entry[key])) * MS - val) <= 500
    decision("clock_" + mode, abs(elapsed - enabled) <= MS, ms(elapsed - enabled))
    return elapsed


def bounds(capacity, w, run, refs, drop):
    """Range over read controls, display uncertainty, clock precision and signed extra cost."""
    center = capacity * w - run - (capacity - 1) * drop
    # The control runtime is a subtraction in P. Assign independent
    # fractional clock errors to both runtimes, in adverse directions.
    lo = center + min(refs) * (1 - PPM) - PPM * run - capacity * 500 - 5 * MS
    hi = center + max(refs) * (1 + PPM) + PPM * run + capacity * 500 + 5 * MS
    return lo, hi


def check(data, layout, mode, refs, drop):
    """Build each paid-disposal identity with the same-process reading and its own wall."""
    n = 10 if mode == roles.DIRECT else 1
    p = []
    values = []
    zeros = []
    limits = []
    for i, task in enumerate(observer.whole(data, layout, mode)):
        row = json.loads(data[f"perf_stat/{layout}-{mode}-core-r{i}.json"])
        w = F(str(row["wall_s"])) * 10**9
        assert w.denominator == 1 and w > drop > 0
        run = task["en"]
        cpu = run - observer.average(refs)
        p.append(cpu)
        room = n * w - cpu
        hole = room - (n - 1) * drop
        assert hole == n * (w - drop) - (cpu - drop)
        lo, hi = bounds(n, w, run, refs, drop)
        assert lo <= hole <= hi
        zeros.append(hole)
        limits.append((lo, hi))
        if n > 1:
            values.append(room / (n - 1))
        emit(
            "row",
            layout,
            mode,
            i,
            ms(w),
            ms(run),
            ms(cpu),
            ms(room),
            ms(values[-1]) if values else "-",
            ms(hole),
            ms(-hole),
            ms(lo),
            ms(hi),
            ms(hole - 5 * (n - 1) * MS),
            ms(hole + 5 * (n - 1) * MS),
        )
    (seen,) = [
        line
        for line in (HERE / "observer.txt").read_text().splitlines()
        if line.startswith(f"check {layout} {mode} en ")
    ]
    assert abs(F(seen.split()[6]) - observer.average(p)) < F(1, 100000)
    emit(
        "summary",
        layout,
        mode,
        ms(observer.average(p)),
        ms(min(zeros)),
        ms(qr(zeros)),
        ms(max(zeros)),
        sum(x < 0 for x in zeros),
    )
    if n == 1:
        decision("serial", abs(qr(zeros)) < 3 * MS, ms(qr(zeros)))
        return None
    lo = min(x for x, y in limits)
    hi = min(y for x, y in limits)
    emit("threshold", layout, ms(min(values)), ms(qr(values)), ms(max(values)), ms(lo), ms(hi))
    decision("range", 35 * MS <= qr(values) <= 55 * MS, ms(qr(values)))
    decision("negative", min(zeros) < 0, ms(min(zeros)))
    return lo < 0 < hi


def main():
    """Do not associate a measured API time with any derived threshold."""
    data, config = observer.sources()
    emit("disposal layout mode first later elapsed enabled later_less_elapsed")
    emit(
        "row layout mode repetition W runtime P room max_D zero_slack required_E_minus_U low high Dplus5 Dminus5"
    )
    emit("summary layout mode mean_P min_slack median_slack max_slack n_negative")
    emit("threshold layout min median max stressed_min_low stressed_min_high")
    changes = []
    for layout in ledger.BUILDS:
        refs = [r["en"] for r in observer.whole(data, layout, "read_only")]
        for mode in (roles.SERIAL, roles.DIRECT):
            drop = allowance(data, config, layout, mode)
            change = check(data, layout, mode, refs, drop)
            if change is not None:
                changes.append(change)
    decision("straddle", any(changes), *changes)


if __name__ == "__main__":
    assert __debug__
    main()
