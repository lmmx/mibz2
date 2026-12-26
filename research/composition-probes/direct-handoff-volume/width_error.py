#!/usr/bin/env python3
"""Sensitivity only. Never substitute an admissible E for a measurement."""

from statistics import median

import width as w

DQ, DW, DT = 0.054, 0.05, 0.0005
REQUESTS = (16, 10, 20)


def possible_costs(cells):
    """For each round exhibit two allocations, consistent across both ten controls."""
    # Choose the least common slack or largest common work that keeps E nonnegative.
    result = {"equal_slack": [], "equal_work": []}
    for i in range(w.N):
        cap = [cells[t][i][0] * w.CASES[t] for t in REQUESTS]
        proxy = [cells[t][i][3] for t in REQUESTS]
        z = max(0, max(a - p for a, p in zip(cap, proxy, strict=True)))
        common = min(*cap, *proxy)
        for label, cpu in (
            ("equal_slack", [a - z for a in cap]),
            ("equal_work", [common] * len(cap)),
        ):
            for a, p, c in zip(cap, proxy, cpu, strict=True):
                assert 0 < c <= min(a, p) + 1e-9
                result[label].append(p - c)
            for j in (1, 2):
                gap = cap[j] - cap[0]
                s = cpu[j] - cpu[0]
                h = (cap[j] - cpu[j]) - (cap[0] - cpu[0])
                assert abs(h + s - gap) < 1e-9
                assert abs(s if label == "equal_work" else h) < 1e-9
    for label, errors in result.items():
        assert len(errors) == 3 * w.N
        print(
            label,
            "E min median max",
            *(f"{v:.4f}" for v in (min(errors), median(errors), max(errors))),
        )


def threshold(cells, control):
    rows = []
    for a, b in zip(cells[control], cells[16], strict=True):
        s10 = a[3] - b[3]
        d10 = 10 * a[0] - 8 * b[0]
        rows.append((s10, s10 - d10 / 2))
    # T enters P with coefficient +1. For the second contrast it enters with
    # coefficients -4 and +3 in the ten and eight terms after combining clocks.
    for name, xs, coeff in zip(
        ("positive", "majority"), zip(*rows, strict=True), (2, 7), strict=True
    ):
        facts = w.ci(xs)
        price = 2 * (DQ + DW) + coeff * DT
        low = facts[1] - price
        print(
            control,
            name,
            "paired mean lo hi lower_with_rounding",
            *(f"{v:.4f}" for v in (*facts, low)),
        )
        yield low > (60 if name == "positive" else 20)


def grid(rows):
    failed = 0
    forecasts = []
    for build in w.l.BUILDS:
        cells = {t: list(w.measures(w.get(rows, "cand", build, t), t)) for t in REQUESTS}
        print(build, "request signed_P_minus_NT_min median max zero_infeasible_with_rounding")
        floor, upper = [], []
        for t, group in cells.items():
            n = w.CASES[t]
            assert len(group) == w.N
            bound = [p - a * n for a, _, _, p, _ in group]
            assert min(x[3] for x in group) > DQ + DW + DT
            bad = sum(v > DQ + DW + (n - 1) * DT for v in bound)
            failed += bad
            print(t, *(f"{x:.4f}" for x in (min(bound), median(bound), max(bound))), bad)
            floor.append(max(bound))
            upper.append(min(p for _, _, _, p, _ in group))
        lo, hi = max(floor), min(upper)
        print("joint E exact displays interval", f"{lo:.4f}", f"{hi:.4f}")
        forecasts.extend([15 <= lo <= 60, lo <= min(hi, 60)])
        for control in (10, 20):
            forecasts.extend(threshold(cells, control))
        possible_costs(cells)
        forecasts.append(True)
    forecasts.append(failed >= 60)
    print("zero infeasible with rounding", failed, "/", 6 * w.N)
    print("forecasts", sum(forecasts), "/", len(forecasts))


if __name__ == "__main__":
    assert __debug__
    rows = w.records()
    grid(rows)
