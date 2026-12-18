#!/usr/bin/env python3
"""Readback of the pool delivery delay receipt (lead 0's test B).

Usage: readback.py RUN
  RUN  extracted pool-delivery-delay/run-20261208T131145Z (score.json, raw_runs.jsonl)

Reads only. The frozen verdict is the frozen `physical.py score` at the ready pin 3daa2cda
(branch claude/project-thread-ntxzrv); it was rerun from the archived raw rows and reproduced
the workstation's outcome line exactly. This script checks that the recorded test B outcome
follows from the recorded per-arm conditions under the frozen thresholds, then prints a
post-hoc mechanism table (delivering thread busy time, median hold, fresh allocation, waiting)
that is a reading chosen after the data, not part of the frozen rule.
"""

import json
import statistics
import sys

FRESH_SHARE = 0.01
WAIT_RISE = 0.25
POOL_STATS = (
    "fresh_outputs",
    "reused_outputs",
    "fresh_output_bytes",
    "grown_output_bytes",
    "recycled_outputs",
    "dropped_outputs",
    "peak_held_blocks",
    "peak_held_bytes",
    "passed_results",
    "symbol_growths",
    "symbol_growth_bytes",
)


def main(argv):
    """Check the recorded test B outcome and print the post-hoc mechanism table."""
    run = argv[1]
    with open(f"{run}/score.json") as fh:
        s = json.load(fh)
    assert s["problems"] == [], s["problems"]
    sm = s["summary"]
    tb = sm["test_b"]
    with open(f"{run}/raw_runs.jsonl") as fh:
        rows = [json.loads(line) for line in fh]
    out_bytes = rows[0]["child"]["out"]
    by = {}
    for r in rows:
        by.setdefault(r["arm"], []).append(r)

    def med_stat(arm, name):
        i = POOL_STATS.index(name)
        return statistics.median(r["child"]["pool_stats"][i] for r in by[arm])

    for arm, v in tb["arms"].items():
        clean = med_stat(arm + "t", "fresh_output_bytes") <= FRESH_SHARE * out_bytes
        assert clean == v["clean"], (arm, clean)
        assert (v["waiting_rel"] >= WAIT_RISE) == v["waiting_varied"], arm
        assert v["qualifies"] == (
            v["concurrency_held"] and v["delay_realised"] and v["waiting_varied"] and v["clean"]
        )
    assert tb["qualifying"] == [] and tb["outcome"] == "UNTESTED" and tb["removal"] == "UNTESTED"
    print(
        "frozen test B outcome consistent with the recorded conditions: UNTESTED; "
        f"control waiting {tb['control_waiting_bytes'] / 1e6:.1f} MB"
    )
    for arm, v in sm["verdict"].items():
        r = v["wall_ratio"]
        wall = "FASTER" if r[2] < 1 else "SLOWER" if r[1] > 1 else "WALL-UNRESOLVED"
        assert wall == v["wall"], (arm, wall, v["wall"])

    # Post-hoc: what the zero-delay control did that the registration did not expect.
    e = sm["explanation"]
    print(
        "arm\tactive\tbusy\tMB waiting\tpeak MB\thold ms\tdeliverer busy ms\twall ms\t"
        "decode core-ms\tfresh MB\tdeliverer MB/ms"
    )
    for arm in ("PCa0nLt", "PD0Ca0nLt", "PD250Ca0nLt", "PD1000Ca0nLt", "PD2500Ca0nLt"):
        x = e[arm]
        fresh = med_stat(arm, "fresh_output_bytes")
        print(
            f"{arm}\t{x['span_active_decoders']:.2f}\t{x['span_busy_workers']:.2f}\t"
            f"{x['mean_waiting_bytes'] / 1e6:.1f}\t{x['peak_waiting_bytes'] / 1e6:.1f}\t"
            f"{x['hold_median_ns'] / 1e6:.2f}\t{x['reader_busy_ns'] / 1e6:.1f}\t"
            f"{x['wall_ns'] / 1e6:.1f}\t{x['decode_sum_ns'] / 1e6:.1f}\t{fresh / 1e6:.1f}\t"
            f"{out_bytes / x['reader_busy_ns'] * 1e6 / 1e6:.1f}"
        )
    p, c = e["PCa0nLt"], e["PD0Ca0nLt"]
    dw = (c["mean_waiting_bytes"] - p["mean_waiting_bytes"]) / 1e6
    dd = (c["decode_sum_ns"] - p["decode_sum_ns"]) / 1e6
    print(
        f"post-hoc, production against the zero-delay control, medians (not a frozen comparison): "
        f"+{dw:.1f} MB waiting, {dd:+.1f} core-ms decode, {dd / dw:.2f} core-ms per MB; "
        f"active decoders {c['span_active_decoders'] / p['span_active_decoders'] - 1:+.1%}"
    )
    for arm, v in tb["arms"].items():
        mid, lo, hi = (x / 1e6 for x in v["slope_ns_per_mb"])  # point, then interval
        print(
            f"{arm}: slope {mid:.2f} [{lo:.2f}, {hi:.2f}] core-ms per MB beyond the control "
            f"(+{v['added_waiting_bytes'] / 1e6:.1f} MB; not clean, so without standing)"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
