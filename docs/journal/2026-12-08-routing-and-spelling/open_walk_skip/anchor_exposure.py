#!/usr/bin/env python3
"""Verify the fixed anchor trials, split paid rounds and price one-batch lookahead.

Run beside the checked-in CSVs. Integer service costs use instruction equivalents.
"""

from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path
import csv

root = Path(__file__).resolve().parent
phases = ("start", "full", "tail")
arms = ((4, 16), (4, 32), (4, 64), (8, 16), (16, 16))


def read(name):
    with (root / (name + ".csv")).open() as f:
        for row in csv.DictReader(f):
            yield {key: int(v) if key != "kind" else v for key, v in row.items()}


def rounds(h, p):
    return (h + p - 1) // p


def controls(r):
    return r["edge"] - r["visit"]


def waves(r, p):
    return controls(r) + sum(r[f"{j}_p{p}"] for j in phases)


def check_blocks():
    old = {(r["block"], r["k"]): r for r in read("lane_scale")}
    rows = defaultdict(dict)
    totals = defaultdict(Counter)
    for r in read("anchor_exposure"):
        k, a, b = r["k"], r["anchors"], r["block"]
        ref = old[b, k]
        for key in ("n", "m", "decoded", "crc", "cold"):
            assert r[key] == ref[key]
        assert r["edge"] >= r["cold"] == (r["m"] + 15) // 16
        assert r["total"] == sum(r[x] for x in ("edge", "dict", "write", "assemble", "map"))
        assert r["start_visits"] == r["start_batches"] == a
        assert r["m"] == sum(r[j + "_visits"] for j in phases)
        assert r["busy"] == r["full_visits"] == k * r["full_batches"]
        assert r["n"] == 4096 * r["chunks"] + r["tails"]
        if a == 16:
            assert all(r[x] == ref[x] for x in r.keys() & ref.keys())
            for p in (4, 8):
                assert waves(r, p) == controls(ref) + sum(
                    rounds(i, p) * ref[f"h{i}"] for i in range(17)
                )
        if k == 4:
            assert waves(r, 4) == waves(r, 8)
        assert b not in rows[k, a]
        rows[k, a][b] = r
        totals[k, a].update(r)
    assert set(rows) == set(arms)
    base = totals[4, 16]
    for arm in arms:
        r = totals[arm]
        assert sorted(rows[arm]) == list(range(1, 234))
        print(
            "K,A",
            arm,
            "full %",
            round(100 * r["busy"] / r["m"], 3),
            "starts, full, tail, control",
            *(r[j + "_p4"] for j in phases),
            controls(r),
        )
        print(
            "P4 P8 solo-refill shared-refill all-cold all-refill all",
            waves(r, 4),
            waves(r, 8),
            r["solo"] - r["cold"],
            r["edge"] - r["cold"],
            r["all_cold"],
            r["total"] - r["all_cold"],
            r["total"],
        )
        print("control reads, tails, slices", r["control"], r["tails"], r["slices"])
        for p in (4, 8):
            delta = [waves(rows[4, 16][b], p) - waves(v, p) for b, v in rows[arm].items()]
            assert sum(delta) == waves(base, p) - waves(r, p)
            print(
                "P",
                p,
                "saving, better blocks, share of 4->8",
                sum(delta),
                sum(d > 0 for d in delta),
                round(sum(delta) / (waves(base, p) - waves(totals[8, 16], p)), 5),
            )
    print(
        "K4-K8",
        *(base[j + "_p4"] - totals[8, 16][j + "_p4"] for j in phases),
        controls(base) - controls(totals[8, 16]),
    )
    return totals


def cross(totals):
    # Each individual arm is partitioned by the phase of the SAME ranks
    # under the other arm. A batch with zero misses pays nothing.
    x = defaultdict(Counter)
    for row in read("exposure_pair"):
        k, start, width, t, m, y, n = (
            row[f]
            for f in (
                "k",
                "start",
                "active",
                "opposite_tail",
                "miss_at_tail",
                "miss_else",
                "batches",
            )
        )
        assert 0 <= m <= t <= width <= k and 0 <= y <= width - t
        phase = "start" if start else "full" if width == k else "tail"
        assert not start or (width == 1 and t == 0)
        w = n * rounds(m + y, 4)
        z = x[k]
        z[phase] += n * width
        z[phase + "_to_tail"] += n * t
        z[phase + "_p4"] += w
        z["miss"] += n * (m + y)
        z["forced"] += w * (y == 0)
        z["possible"] += w * (m != 0)
        z["equal"] += w * Fraction(m, m + y or 1)
    for k in (4, 8):
        z, own, other = x[k], totals[k, 16], totals[12 - k, 16]
        for name in phases:
            assert z[name] == own[name + "_visits"] and z[name + "_p4"] == own[name + "_p4"]
        assert z["miss"] == own["visit"]
        assert sum(z[j + "_to_tail"] for j in phases) == other["tail_visits"]
        assert z["forced"] <= z["equal"] <= z["possible"]
        print(
            k,
            "to opposite tail from full, tail",
            z["full_to_tail"],
            z["tail_to_tail"],
            "rounds forced, equal, possible",
            z["forced"],
            float(z["equal"]),
            z["possible"],
        )
    assert x[8]["tail_to_tail"] == x[4]["tail_to_tail"]
    saved = waves(totals[4, 16], 4) - waves(totals[8, 16], 4)
    for key in ("possible", "equal", "forced"):
        tail = x[4]["tail_p4"] - x[8][key]
        print("old tail savings", key, float(tail), float(tail / saved))
    assert 2 * (x[4]["tail_p4"] - x[8]["forced"]) < saved


def check_hist(totals):
    hist = defaultdict(list)
    for r in read("exposure_hist"):
        k, a, d, h, n = (r[x] for x in ("k", "anchors", "active", "misses", "batches"))
        assert r["kind"] in ("start", "first", "steady") and 0 <= h <= d <= k
        hist[k, a].append((r["kind"], d, h, n))
    for arm in arms:
        v = hist[arm]
        assert sum(n * h for _, d, h, n in v) == totals[arm]["visit"]
        assert sum(n * d for _, d, h, n in v) == totals[arm]["m"]
        for j in phases:
            sub = [
                (h, n)
                for kind, d, h, n in v
                if ("start" if kind == "start" else "full" if d == arm[0] else "tail") == j
            ]
            assert sum(n for h, n in sub) == totals[arm][j + "_batches"]
            for p in (4, 8):
                assert sum(n * rounds(h, p) for h, n in sub) == totals[arm][f"{j}_p{p}"]
    return hist


def rust():
    # Callgrind run::<K> scope as recorded, never claimed to price all M2 work.
    rows = {}
    for line in (root / "rust_lanes/results.txt").read_text().splitlines():
        fields = line.replace(",", "").split()
        if len(fields) < 2 or fields[1] not in ("K=4", "K=8", "K=16"):
            continue
        k = int(fields[1][2:])
        if fields[0] == ("stock" if k == 4 else "macro"):
            rows[k] = int(fields[-5]), int(fields[-2]) + int(fields[-1])
    assert set(rows) == {4, 8, 16}
    return rows


def exposure(totals):
    hist, work = check_hist(totals), rust()
    for i, j in ((4, 8), (8, 16)):
        di, df = (b - a for a, b in zip(work[i], work[j]))
        dw = waves(totals[i, 16], 4) - waves(totals[j, 16], 4)
        print(
            i,
            j,
            "delta Ir, LL, rounds saved, thresholds b=0/10",
            di,
            df,
            dw,
            di / dw,
            (di + 10 * df) / dw,
        )

    # a and B in instruction equivalents. For an uninterrupted run only,
    # at most min(B, e*d) of the previous batch can hide the next loads.
    def residual(k, p, a, e, B):
        return a * controls(totals[k, 16]) + sum(
            n * max(0, a * rounds(h, p) - (min(B, e * d) if kind == "steady" else 0))
            for kind, d, h, n in hist[k, 16]
        )

    scores = {}
    for p in (4, 8):
        for B in (0, 32, 64, 128):
            costs = {k: residual(k, p, 80, 8, B) for k in work}
            if B == 0:
                assert all(v == 80 * waves(totals[k, 16], p) for k, v in costs.items())
            print("P, B", p, B, "residual 4/8/16", *(costs[k] for k in (4, 8, 16)))
            for b in (0, 10):
                score = {k: ir + costs[k] + b * ll for k, (ir, ll) in work.items()}
                scores[p, B, b] = score
                print(" b", b, "8-4,16-8", score[8] - score[4], score[16] - score[8])
    # Same K=4 and K=8 scores, opposite implications for K=16.
    for p, b in ((4, 0), (8, 10)):
        x, y = scores[p, 64, b], scores[p, 128, b]
        assert all(x[k] == y[k] for k in (4, 8)) and x[16] > x[8] > y[16]
    assert scores[4, 0, 0][4] > scores[4, 0, 0][8] and scores[4, 32, 0][4] < scores[4, 32, 0][8]

    # Same miss positions, same total emission, different readiness.
    def finish(E):
        L = (0, 10, 0)
        return L[0] + sum(max(u, v) for u, v in zip(E, L[1:])) + E[-1]

    assert finish((9, 1, 1)) == 12 and finish((1, 9, 1)) == 20


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    data = check_blocks()
    cross(data)
    exposure(data)
