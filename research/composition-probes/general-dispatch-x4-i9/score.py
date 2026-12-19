#!/usr/bin/env python3
"""The frozen rule of bench-general-dispatch-x4-i9 (README.md), applied to the attempt's
records: `python3 score.py RUNS.jsonl [RUNS.jsonl ...]` (records with `arm`, `corpus` or
`file`, `threads`, `round`, `wall`, `hash`, `termination`, `err`). It reads, it never reruns.

A cell is (build, threads): the candidate's shipped dispatch over master's, the geometric mean
of the paired rounds' wall ratios, with a 95% Student t interval on their logarithms. Every
run must have succeeded and every pair's output hashes agree, and every cell needs at least
MIN_PAIRS pairs, or the attempt is INVALID.

  - regression: a cell whose interval's lower bound is above 1.00;
  - the 8-core gain holds: at 16 threads (eight whole cores) the upper bound is below 1.00 in
    both builds.

MERGE when no cell regresses and the 8-core gain holds; otherwise HOLD."""

import json
import math
import os
import sys
from collections import defaultdict

BUILDS = ("default", "jcc32")
THREADS = (4, 8, 6, 12, 16, 10, 20)
CORES = {4: 4, 8: 4, 6: 6, 12: 6, 16: 8, 10: 10, 20: 10}
GAIN_THREADS = 16
MIN_PAIRS = 12
T95 = {
    1: 12.706,
    2: 4.303,
    3: 3.182,
    4: 2.776,
    5: 2.571,
    6: 2.447,
    7: 2.365,
    8: 2.306,
    9: 2.262,
    10: 2.228,
    12: 2.179,
    15: 2.131,
    20: 2.086,
    30: 2.042,
}


def t95(df):
    return T95[max(k for k in T95 if k <= df)]


def corpus_of(r):
    return r.get("corpus") or os.path.basename(r["file"]).split(".")[0]


def load(paths):
    runs = defaultdict(dict)  # (arm, threads) -> {round: record}
    for p in paths:
        for line in open(p):
            r = json.loads(line)
            arm = r["arm"].split("@", 1)[0]
            if r.get("err") or r.get("termination", "success") != "success":
                sys.exit(
                    f"INVALID: {arm} t={r.get('threads')} round {r.get('round')}: {r.get('err')}"
                )
            if corpus_of(r) != "wikidata-x4":
                sys.exit(f"INVALID: unregistered corpus {corpus_of(r)!r}")
            key = (arm, r["threads"])
            if r["round"] in runs[key]:
                sys.exit(f"INVALID: {arm} t={r['threads']} round {r['round']} twice")
            runs[key][r["round"]] = r
    return runs


def cell(runs, build, t):
    x, y = runs.get((f"cand-{build}", t), {}), runs.get((f"master-{build}", t), {})
    if set(x) != set(y):
        sys.exit(f"INVALID: {build} at {t}: unpaired rounds {sorted(set(x) ^ set(y))}")
    logs = []
    for rnd in sorted(x):
        if x[rnd]["hash"] != y[rnd]["hash"]:
            sys.exit(f"INVALID: {build} at {t}, round {rnd}: output hashes disagree")
        logs.append(math.log(x[rnd]["wall"] / y[rnd]["wall"]))
    n = len(logs)
    if n < MIN_PAIRS:
        sys.exit(f"INVALID: {build} at {t}: {n} pairs (< {MIN_PAIRS})")
    m = sum(logs) / n
    half = t95(n - 1) * math.sqrt(sum((v - m) ** 2 for v in logs) / (n - 1)) / math.sqrt(n)
    return math.exp(m), math.exp(m - half), math.exp(m + half), n


def main(paths):
    runs = load(paths)
    regress, gain = [], True
    print("## the candidate's shipped dispatch over master, Wikidata x4 (one prepared file)")
    for build in BUILDS:
        for t in THREADS:
            est, lo, hi, n = cell(runs, build, t)
            note = ""
            if lo > 1.0:
                regress.append(
                    f"{build} {CORES[t]} cores {t} threads {est:.4f} [{lo:.4f}, {hi:.4f}]"
                )
                note = "  REGRESSION"
            if t == GAIN_THREADS and not hi < 1.0:
                gain = False
                note += "  8-core gain not shown"
            print(
                f"  {build} {CORES[t]} cores, {t} threads: {est:.4f} [{lo:.4f}, {hi:.4f}] n={n}{note}"
            )
    print()
    print("regressions: " + ("none" if not regress else "; ".join(regress)))
    print(
        f"8-core gain (16 threads, both builds, upper bound < 1.00): {'holds' if gain else 'not shown'}"
    )
    print("VERDICT: " + ("MERGE" if not regress and gain else "HOLD"))


if __name__ == "__main__":
    main(sys.argv[1:])
