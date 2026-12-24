#!/usr/bin/env python3
"""Audit b011524e's conditional predictor. Histogram counts are replay data.
All cycle and occupancy values in this file are synthetic.
"""

import csv
from pathlib import Path
import sys

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent))
import predict16 as model


def check():
    hist, ctrl = model.load()
    with (here / "pinned.csv").open() as f:
        ir = {int(r["k"]): int(r["Ir"]) for r in csv.DictReader(f) if r["scope"] == "walk"}
    steady = {}
    for k in (4, 8, 16):

        def count(phase):
            rows = [(h, n) for kind, d, h, n in hist[k] if kind == phase]
            return sum(n for h, n in rows), sum(n * h for h, n in rows)

        first = count("first")
        assert first[1] == 0
        assert all(h <= 1 for t, d, h, n in hist[k] if t == "start")
        print(k, "start batches/misses", count("start"), "first", first, "control misses", ctrl[k])
        steady[k] = [r for r in hist[k] if r[0] == "steady"]

    # Both worlds pass the pinned Ir ratios exactly. For 4/8 use one uop per
    # instruction and three non-S instructions per cycle, as in the self-test.
    P = {4: 3.0, 8: 4.5, 16: 6.5}
    ipc, lat = 3.0, 60.0
    data = {}
    for k in (4, 8, 16):
        work = ir[k] / ipc
        S = model.stalls(hist, ctrl, k, lat, model.ROB / ipc, P[k], work / model.VISITS)
        # The occupancy ratio is the same even when more cycles have no pending load.
        q = work / 2
        data[k] = {
            key: [v] * 12
            for key, v in dict(
                cycles=work + S,
                instructions=ir[k],
                stalls_l2_miss=S,
                pending=P[k] * q,
                pending_cycles=q,
                uops_issued=ir[k],
            ).items()
        }
    s = {k: model.summarise(row) for k, row in data.items()}
    print("Synthetic sensitivity at lambda 60, all starts and firsts made free")
    for k in (4, 8, 16):
        fit = model.lam_for(steady, ctrl, k, s[k]["B_rob"], s[k], s[k]["stalls_l2_miss"][0])
        print(k, "refitted lambda", round(fit, 6))
    lo, hi = model.fit_rob(hist, ctrl, s[4], s[8])
    C8 = s[8]["cycles"][0]
    W = ir[16] / s[8]["ipc_w"]

    def S16(p, lam):
        return model.stalls(hist, ctrl, 16, lam, s[8]["B_rob"], p, W / model.VISITS)

    def gap(p):
        return W + S16(p, (lo + hi) / 2) - C8

    a, b = 1.0, float(model.PCAP)
    assert gap(a) > 0 > gap(b)
    for _ in range(60):
        m = (a + b) / 2
        if gap(m) > 0:
            a = m
        else:
            b = m
    print("Synthetic F1 lambda", round(lo, 5), round(hi, 5), "P*", round(b, 5), "P16", P[16])
    assert P[16] > b
    for extra in (0, 5_000_000):
        x = model.summarise(dict(data[16], cycles=[v + extra for v in data[16]["cycles"]]))
        # With common calibration IPC and uop density the F2 envelope reduces to
        # two lambda endpoints. No measurement error is needed for this example.
        p = x["P"]
        assert abs(p - P[16]) < 1e-9 and S16(p, lo) <= x["stalls_l2_miss"][0] <= S16(p, hi)
        assert x["instructions"][0] == ir[16]
        delta = x["cycles"][0] - C8
        print("F2 pass, extra non-S cycles", extra, "C16-C8", round(delta))
        assert (delta > 0) == bool(extra)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    check()
