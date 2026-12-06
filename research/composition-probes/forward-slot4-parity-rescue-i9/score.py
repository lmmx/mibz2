#!/usr/bin/env python3
"""Frozen scorer for decoder-composition--forward-slot4-parity-rescue-i9 (REGISTRATION.md).

Reads one or more *final* cooperative bundles (each a directory holding plan.json and every
batch-NNNN.json, as bench/cooperative.py archives them), re-verifies each grid with
bench/coop_measure.verify_grid, and applies the registered decision rule. Nothing here
measures; nothing here is a production verdict.

    python3 score.py BUNDLE_DIR [BUNDLE_DIR ...] [--json]
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import statistics
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
from coop_measure import verify_grid  # noqa: E402
from mtf_fold import paired_ratio_ci  # noqa: E402

REF = "fs4-ship"
AA = "fs4-ship-aa"
ORIG = "fs4-fwd-orig"
CANDIDATES = ("fs4-parity", "fs4-parity-floor")
PRIMARY = ("wikidata", "text")
GUARDS = ("runs", "pattern")
AA_MAX_WIDTH = 1.06  # A/A interval hi/lo must be at most this, and contain 1
GUARD_HARM = 1.05  # the original screen's guard repair threshold (paired point ratio)
RSS_REPAIR = 1.10  # the original screen's RSS repair threshold (median paired ratio)
GAIN_THREADS = (8, 10)  # the original screen's transfer condition: a Wikidata gain at 8+


def corpus_of(file):
    return Path(file).name.split(".")[0]


def load(bundle):
    bundle = Path(bundle)
    plan = json.loads((bundle / "plan.json").read_text())
    rows = [json.loads(p.read_text()) for p in sorted(bundle.glob("batch-*.json"))]
    return plan, verify_grid(plan, rows)


def cells(plan, samples):
    """{(corpus, threads): {arm: {round: sample}}} for the plan's mibz2 arms."""
    out = {}
    for s in samples:
        if s["arm"] not in (REF, AA, ORIG) + CANDIDATES:
            continue
        key = (corpus_of(s["file"]), s["threads"])
        out.setdefault(key, {}).setdefault(s["arm"], {})[s["round"]] = s
    for key, arms in out.items():
        rounds = {frozenset(v) for v in arms.values()}
        if len(rounds) != 1 or REF not in arms or AA not in arms:
            raise ValueError(f"unpaired cell {key}")
    return out


def ratio(arms, arm, field="wall"):
    rounds = sorted(arms[REF])
    num = [arms[arm][r][field] for r in rounds]
    den = [arms[REF][r][field] for r in rounds]
    return paired_ratio_ci(num, den)


def rss(arms, arm):
    rounds = sorted(arms[REF])
    return statistics.median(arms[arm][r]["rss_kb"] / arms[REF][r]["rss_kb"] for r in rounds)


def score_cells(all_cells):
    report = {}
    for (corpus, t), arms in sorted(all_cells.items()):
        aa = ratio(arms, AA)
        valid = (
            all(math.isfinite(x) for x in aa)
            and aa[1] <= 1.0 <= aa[2]
            and aa[2] / aa[1] <= AA_MAX_WIDTH
        )
        row = {"corpus": corpus, "threads": t, "rounds": len(arms[REF]), "aa": aa, "valid": valid}
        for arm in (ORIG,) + CANDIDATES:
            if arm in arms:
                row[arm] = {"wall": ratio(arms, arm), "rss": rss(arms, arm)}
        report[f"{corpus}/{t}"] = row
    return report


def verdict(report, arm):
    """The registered per-candidate verdict (REGISTRATION.md section 5)."""
    rows = [r for r in report.values() if arm in r]
    primary = [r for r in rows if r["corpus"] in PRIMARY]
    if not primary or any(not r["valid"] for r in primary if r["threads"] in (4, 8)):
        return "INVALID"
    if any(r["valid"] and r[arm]["wall"][1] > 1.0 for r in primary):
        return "STILL-HARMS"
    sensitive = any(
        r["valid"] and ORIG in r and r[ORIG]["wall"][1] > 1.0
        for r in primary
        if r["corpus"] == "text"
    )
    guards = [r for r in rows if r["corpus"] in GUARDS]
    if any(r[arm]["wall"][0] > GUARD_HARM for r in guards) or any(
        r[arm]["rss"] > RSS_REPAIR for r in rows
    ):
        return "NEEDS-REPAIR"
    gain = any(
        r["valid"] and r[arm]["wall"][2] < 1.0
        for r in primary
        if r["corpus"] == "wikidata" and r["threads"] in GAIN_THREADS
    )
    if not sensitive:
        return "INSENSITIVE"
    return "TRANSFERS" if gain else "RESCUED-NO-GAIN"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("bundles", nargs="+", type=Path)
    p.add_argument("--json", action="store_true")
    a = p.parse_args()
    all_cells = {}
    for b in a.bundles:
        plan, samples = load(b)
        all_cells.update(cells(plan, samples))
    report = score_cells(all_cells)
    result = {"cells": report, "verdicts": {arm: verdict(report, arm) for arm in CANDIDATES}}
    if a.json:
        print(json.dumps(result, indent=1, sort_keys=True))
        return
    for key, r in report.items():
        line = f"{key:14} n={r['rounds']:3} A/A {r['aa'][0]:.4f} [{r['aa'][1]:.4f},{r['aa'][2]:.4f}]"
        line += " valid" if r["valid"] else " INVALID"
        for arm in (ORIG,) + CANDIDATES:
            if arm in r:
                w = r[arm]["wall"]
                line += f" | {arm} {w[0]:.4f} [{w[1]:.4f},{w[2]:.4f}] rss {r[arm]['rss']:.3f}"
        print(line)
    print(json.dumps(result["verdicts"]))


if __name__ == "__main__":
    main()
