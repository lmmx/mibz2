#!/usr/bin/env python3
"""Readback of the pool concurrency sweep receipt (lead 0's test A).

Usage: readback.py RUN
  RUN  extracted pool-concurrency-sweep/run-20261208T115239Z (score.json)

Reads only. The frozen verdict is physical.py's score.json at the ready pin 9d445f31. The
bundle on the evidence branch lacks raw_runs.jsonl (bench/bundle.sh leaves out files over
50 MB), so the frozen scorer cannot be rerun from it; this script instead checks that the
recorded verdicts follow from the recorded summary under the frozen thresholds, and prints
post-hoc residuals of every traced arm from the held arms' line. The residuals are a reading
chosen after the data, not part of the frozen rule.
"""

import json
import sys

HELD_FRACTION = 0.5
MIN_HELD = 4
MIN_SPAN = 2.0
ABOVE = 1.05
MARGIN = 0.05


def ols(xs, ys):
    """Least-squares slope and intercept."""
    mx, my = sum(xs) / len(xs), sum(ys) / len(ys)
    sxx = sum((x - mx) ** 2 for x in xs)
    slope = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sxx
    return slope, my - slope * mx


def main(argv):
    """Check the recorded verdicts and print the post-hoc residuals."""
    run = argv[1]
    with open(f"{run}/score.json") as fh:
        s = json.load(fh)
    assert s["problems"] == [], s["problems"]
    c = s["summary"]["curve"]
    pts = c["points"]
    ctrl = pts["PCa0nLt"]
    held = sorted(
        a
        for a, p in pts.items()
        if a != "PCa0nLt" and p["waiting_bytes"] <= HELD_FRACTION * ctrl["waiting_bytes"]
    )
    assert held == sorted(c["held"]), (held, c["held"])
    assert len(held) >= MIN_HELD
    act = [pts[a]["active"] for a in held]
    span = max(act) - min(act)
    assert span >= MIN_SPAN and abs(span - c["span"]) < 1e-9
    lo, mid, hi = c["slope_ns"]
    curve = (
        "CONCURRENCY-RAISES-COST"
        if lo > 0
        else "CONCURRENCY-DOES-NOT-RAISE-COST"
        if hi < 10e6
        else "SLOPE-UNRESOLVED"
    )
    assert curve == c["outcome"]
    in_range = min(act) <= ctrl["active"] <= ABOVE * max(act)
    assert in_range == c["in_range"] and not in_range and c["split"] == "OUT-OF-RANGE"
    for arm, v in s["summary"]["verdict"].items():
        r = v["wall_ratio"]
        wall = "FASTER" if r[2] < 1 else "SLOWER" if r[1] > 1 else "WALL-UNRESOLVED"
        assert wall == v["wall"], (arm, wall, v["wall"])
    print(
        f"frozen verdicts consistent with the recorded summary: {curve}; OUT-OF-RANGE; held {held}"
    )
    print(
        f"rule's line (mean of per-round fits): slope {lo / 1e6:+.1f} core-ms/decoder; "
        f"predicts {c['prediction_ns'] / 1e6:.1f} at {ctrl['active']:.2f} (control {ctrl['decode_ns'] / 1e6:.1f})"
    )
    # Post-hoc: one line through the held arms' medians, residual of every traced arm from it.
    slope, icpt = ols(act, [pts[a]["decode_ns"] for a in held])
    print(
        f"post-hoc median line: slope {slope / 1e6:+.1f} core-ms/decoder, intercept {icpt / 1e6:.1f}"
    )
    print("arm\tactive\tMB waiting\tdecode core-ms\tline\tresidual\theld")
    for arm in sorted(pts, key=lambda a: pts[a]["active"]):
        p = pts[arm]
        line = icpt + slope * p["active"]
        print(
            f"{arm}\t{p['active']:.2f}\t{p['waiting_bytes'] / 1e6:.2f}\t{p['decode_ns'] / 1e6:.1f}\t"
            f"{line / 1e6:.1f}\t{(p['decode_ns'] - line) / 1e6:+.1f}\t{'yes' if arm in held else 'no'}"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
