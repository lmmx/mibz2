#!/usr/bin/env python3
"""Apply the frozen rule of registration.md to raw TSV rows.

    python3 summarise.py RUN1.tsv RETRY.tsv > summary.txt

A cell (m, method) is VALID if its thread-CPU max/min over rounds is <= 1.25; a VOID cell in
RUN1 is replaced by its RETRY cell if that is VALID, otherwise it stays VOID (retried once).
"""
import collections
import csv
import statistics
import sys

BAR_MARGIN = 9.1  # #2800's break-even step on its VM, ns
DECISION_M = 116_600
SPREAD = 1.25


def cells(path):
    d = collections.defaultdict(list)
    for r in csv.DictReader(open(path), delimiter="\t"):
        if r["exact"] != "true":
            sys.exit(f"inexact sample in {path}: {r}")
        d[(int(r["m"]), r["method"])].append(int(r["cpu_ns"]) / (int(r["m"]) * int(r["reps"])))
    return d


def stat(v):
    spread = max(v) / min(v)
    return statistics.median(v), spread, spread <= SPREAD


def main():
    run1, retry = cells(sys.argv[1]), cells(sys.argv[2])
    chosen = {}
    print("cell  median ns/row  spread  status  source")
    for key in sorted(run1):
        med, sp, ok = stat(run1[key])
        src = "run1"
        if not ok and key in retry:
            med2, sp2, ok2 = stat(retry[key])
            if ok2:
                med, sp, ok, src = med2, sp2, ok2, "retry"
            else:
                sp = min(sp, sp2)
                src = "run1+retry VOID"
        chosen[key] = (med, ok)
        print(f"{key[0]:>8} {key[1]:<15} {med:8.2f} {sp:6.3f} {'VALID' if ok else 'VOID ':5}  {src}")
    s, s_ok = chosen[(DECISION_M, "splice1")]
    t, t_ok = chosen[(DECISION_M, "chase-4-full")]
    sp, sp_ok = chosen[(DECISION_M, "splice1-pred")]
    print()
    print(f"decision cell m={DECISION_M}: S=splice1 {s:.2f} ({'VALID' if s_ok else 'VOID'}), "
          f"T4=chase-4-full {t:.2f} ({'VALID' if t_ok else 'VOID'}); splice1-pred {sp:.2f} "
          f"({'VALID' if sp_ok else 'VOID'}, reported only); S/T4 = {s / t:.3f}")
    if not (s_ok and t_ok):
        verdict = "VOID (a decision cell is VOID after its retry; no verdict)"
    elif s > BAR_MARGIN or s >= t:
        verdict = "STOP"
    elif s <= 0.9 * t:
        verdict = "GO to the real-map arm"
    else:
        verdict = "MARGINAL"
    print(f"frozen rule: {verdict}")


if __name__ == "__main__":
    main()
