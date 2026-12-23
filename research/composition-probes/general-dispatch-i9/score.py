#!/usr/bin/env python3
"""The frozen rule of bench-general-dispatch-i9 (README.md), applied to the attempt's
records: `python3 score.py RUNS.jsonl [RUNS.jsonl ...]`. It reads, it never reruns.

Cells pair by global round: arm A over arm B at (corpus, threads) is the geometric mean of
the rounds' wall ratios, with a 95% Student t interval on their logarithms. Every pair's
output hashes must agree, and every run must have succeeded, or the attempt is INVALID."""

import json
import math
import sys
from collections import defaultdict

CORES = {4: 4, 8: 4, 6: 6, 12: 6, 16: 8, 10: 10, 20: 10}
PRIMARY = {"stream": "wikidata", "whole": "wikidata-x4"}
CORPORA = ("wikidata", "wikidata-x4", "text", "random")
LOSS = 1.02  # a confirmed loss: the interval's lower bound above this
T95 = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306,
       9: 2.262, 10: 2.228, 12: 2.179, 15: 2.131, 20: 2.086, 30: 2.042}


def t95(df):
    return T95[max(k for k in T95 if k <= df)]


def load(paths):
    runs = defaultdict(dict)  # (arm, corpus, threads) -> {round: record}
    for p in paths:
        for line in open(p):
            r = json.loads(line)
            arm = r["arm"].split("@", 1)[0]
            if r.get("err") or r.get("termination", "success") != "success":
                sys.exit(f"INVALID: {arm} {r.get('corpus')} t={r.get('threads')} round {r.get('round')}: {r.get('err')}")
            runs[(arm, r["corpus"], r["threads"])][r["round"]] = r
    return runs


def ratio(runs, a, b, corpus, t):
    x, y = runs.get((a, corpus, t), {}), runs.get((b, corpus, t), {})
    logs = []
    for rnd in sorted(set(x) & set(y)):
        if x[rnd]["hash"] != y[rnd]["hash"]:
            sys.exit(f"INVALID: {a} and {b} disagree on {corpus} at {t}, round {rnd}")
        logs.append(math.log(x[rnd]["wall"] / y[rnd]["wall"]))
    n = len(logs)
    if n < 4:
        sys.exit(f"INVALID: {a} over {b} on {corpus} at {t}: {n} pairs")
    m = sum(logs) / n
    half = t95(n - 1) * math.sqrt(sum((v - m) ** 2 for v in logs) / (n - 1)) / math.sqrt(n)
    return math.exp(m), math.exp(m - half), math.exp(m + half), n


def main(paths):
    runs = load(paths)
    fmt = lambda c: f"{c[0]:.4f} [{c[1]:.4f}, {c[2]:.4f}] n={c[3]}"
    adopt = {}
    for fam, primary in PRIMARY.items():
        print(f"## {fam}: general over older (rule 1)")
        supports = {}
        for n in (4, 6, 8, 10):
            ok = True
            for t in sorted(t for t, c in CORES.items() if c == n):
                for corpus in CORPORA:
                    c = ratio(runs, f"general-{fam}", f"older-{fam}", corpus, t)
                    print(f"  {n} cores, {t} threads, {corpus}: {fmt(c)}")
                    if corpus == primary and not c[2] < 1.0:
                        ok = False
                    if c[1] > LOSS:
                        ok = False
            supports[n] = ok
        # the smallest of 4, 6 and 8 supported with every larger of them supported
        new = 10
        for n in (8, 6, 4):
            if supports[n]:
                new = n
            else:
                break
        adopt[fam] = new
        print(f"  supported: {supports}; threshold: {new} cores (registered 10)\n")
    print("## the branch's shipped route over master (rule 2: reported to Louis, never hidden)")
    losses = []
    for fam in PRIMARY:
        for t, n in sorted(CORES.items(), key=lambda x: (x[1], x[0])):
            shipped = f"general-{fam}" if n >= adopt[fam] or n >= 10 else f"older-{fam}"
            for corpus in CORPORA:
                c = ratio(runs, shipped, f"master-{fam}", corpus, t)
                print(f"  {fam} {n} cores, {t} threads, {corpus} ({shipped}): {fmt(c)}")
                if c[1] > 1.0:
                    losses.append((fam, n, t, corpus, c))
    print()
    print(f"thresholds: SHARED_FROM_CORES {adopt['stream']}, DIRECT_FROM_CORES {adopt['whole']}")
    print("i9 loss against master: " + ("none confirmed" if not losses else "; ".join(
        f"{f} {n} cores {t} threads {c}: {fmt(x)}" for f, n, t, c, x in losses)))


if __name__ == "__main__":
    main(sys.argv[1:])
