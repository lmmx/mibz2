#!/usr/bin/env python3
"""T116. grid | freeze train.csv > frozen.json | score frozen.json test.csv"""

import argparse
from collections import defaultdict
import contextlib
import csv
import hashlib
import io
import json
import math
from pathlib import Path
from statistics import median
import sys

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent))
import anchor_exposure as replay

widths = (4, 8, 16)
tolerance = {"S": 0.05, "C": 0.01}
fields = "cycles instructions pending pending_cycles stalls_l2 stalls_l3".split()


def inputs():
    with contextlib.redirect_stdout(io.StringIO()):
        totals = replay.check_blocks()
    hist = replay.check_hist(totals)
    with (here / "pinned.csv").open() as f:
        paid = {
            (r["scope"], int(r["k"])): (int(r["Ir"]), int(r["DLmr"]) + int(r["DLmw"]))
            for r in csv.DictReader(f)
        }
    w4, w8, w16 = (replay.waves(totals[k, 16], 4) for k in widths)
    assert (w4, w8, w16) == (6430931, 5345318, 5290690)
    alpha = (w8 - w16) / (w4 - w8)
    scale = {s: paid[s, 16][0] / paid[s, 8][0] for s in ("walk", "total")}
    return totals, hist, paid, alpha, scale


def grid():
    totals, hist, paid, alpha, scale = inputs()
    print("alpha", alpha, "instruction ratios", scale)
    print("P B W4 W8 W16 score16-score8(b=0) score16-score8(b=10)")
    for p in (1, 2, 3, 4, 8):
        for B in (0, 32, 64, 128):
            waves, score = [], []
            for k in widths:
                control = replay.controls(totals[k, 16])
                rows = hist[k, 16]
                w = control + sum(n * replay.rounds(h, p) for kind, d, h, n in rows)
                waves.append(w)
                cost = 80 * control + sum(
                    n
                    * max(0, 80 * replay.rounds(h, p) - (min(B, 8 * d) if kind == "steady" else 0))
                    for kind, d, h, n in rows
                )
                assert B or cost == 80 * w
                ir, ll = paid["walk", k]
                score.append((cost + ir, ll))
            delta = [
                sum((u - v) * c for u, v, c in zip(score[2], score[1], (1, b))) for b in (0, 10)
            ]
            print(p, B, *waves, *delta)


def pairs(path, want):
    data = defaultdict(dict)
    with path.open() as f:
        for row in csv.DictReader(f):
            s, tag, k = row["scope"], row["pair"], int(row["k"])
            if s not in ("walk", "total") or not tag or k not in want or k in data[s, tag]:
                raise ValueError(f"invalid scope, pair or width {s} {tag} {k}, need {want}")
            c, i, p, q, l2, l3 = (int(row[v]) for v in fields)
            if not (i > 0 and p >= q > 0 and q <= c and 0 < l2 <= c and 0 <= l3 <= c):
                raise ValueError(f"invalid counters {s} {tag} {k}")
            data[s, tag][k] = dict(C=c, I=i, P=p / q, S=l2, L3=l3)
    groups = defaultdict(list)
    for (s, tag), members in data.items():
        if set(members) != set(want):
            raise ValueError(f"incomplete pair {s} {tag}")
        groups[s].append(tuple(members[k] for k in want))
    if not groups or any(len(g) < 12 for g in groups.values()):
        raise ValueError("need 12 or more independent pairs per supplied scope")
    return groups


def freeze(path):
    # A fixed secant in W(4), and constant non-S cycles/instruction at K=8.
    _, _, _, alpha, scale = inputs()
    raw = {
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        "alpha": alpha,
        "tolerance": tolerance,
        "forecast": {},
    }
    for s, g in pairs(path, (4, 8)).items():
        rows = []
        for x, y in g:
            S = y["S"] + alpha * (y["S"] - x["S"])
            C = S + (y["C"] - y["S"]) * scale[s]
            rows.append(
                dict(
                    S=S,
                    C=C,
                    S_ratio=S / y["S"],
                    C_ratio=C / y["C"],
                    I=y["I"] * scale[s],
                    P4=x["P"],
                    P8=y["P"],
                    I8_I4=y["I"] / x["I"],
                    C8_C4=y["C"] / x["C"],
                    S8_S4=y["S"] / x["S"],
                    L3_8=y["L3"],
                )
            )
        raw["forecast"][s] = {k: median(r[k] for r in rows) for k in rows[0]}
        raw["forecast"][s].update(n=len(g), I_scale=scale[s])
    return raw


def interval(xs):
    # Nonparametric two-sided >=95% interval for an independent sample median.
    xs = sorted(xs)
    n = len(xs)
    j, tail = 0, 0
    while 40 * (tail + math.comb(n, j)) <= 2**n:
        tail += math.comb(n, j)
        j += 1
    return xs[j - 1], xs[n - j]


def score(lock, path):
    frozen = json.loads(lock.read_text())
    if frozen["tolerance"] != tolerance:
        raise ValueError("unexpected tolerance")
    by_scope = pairs(path, (8, 16))
    if set(by_scope) != set(frozen["forecast"]):
        raise ValueError("scope mismatch")
    result = {}
    for s, g in by_scope.items():
        out = result[s] = {"n": len(g)}
        for key, tol in tolerance.items():
            f = frozen["forecast"][s][key + "_ratio"]
            ratios = [y[key] / x[key] for x, y in g]
            lo, hi = interval(ratios)
            m = median(ratios)
            if lo > f + tol or hi < f - tol or (f < 1 < lo) or (hi < 1 < f):
                status = "fail"
            elif lo >= f - tol and hi <= f + tol:
                status = "inside tolerance"
            else:
                status = "unresolved"
            out[key] = dict(
                forecast=f,
                observed=m,
                interval=[lo, hi],
                error=m - f,
                carry_error=m - 1,
                status=status,
            )
    return result


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    cli = argparse.ArgumentParser(description=__doc__)
    cmd = cli.add_subparsers(dest="cmd", required=True)
    cmd.add_parser("grid")
    cmd.add_parser("freeze").add_argument("train", type=Path)
    chk = cmd.add_parser("score")
    chk.add_argument("lock", type=Path)
    chk.add_argument("test", type=Path)
    a = cli.parse_args()
    if a.cmd == "grid":
        grid()
    else:
        out = freeze(a.train) if a.cmd == "freeze" else score(a.lock, a.test)
        print(json.dumps(out, indent=2, sort_keys=True))
