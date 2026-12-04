#!/usr/bin/env python3
"""Frozen scorer for decoder-composition--u9-u10-i9-transfer (PROTOCOL.md "Scoring").

    python3 score.py WIKI_PLAN 'WIKI_BATCHES*' [GUARD_PLAN 'GUARD_BATCHES*' ...]

Each PLAN is a registered bench/cooperative/bench-u9u10-*.json at the ready pin; each glob
names the batch records of a final evidence bundle that bench/cooperative.py verify accepted. The grid must pass
bench/coop_measure.verify_grid first; nothing partial is scored. Prints one JSON object:
per-T pair statistics, validity, the primary and guard flags, and the panel's verdict
inputs. Written and frozen before any physical data.
"""

from __future__ import annotations

import json
import math
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))

import coop_decoder  # noqa: E402  (geo_ci: the existing paired-ratio interval)
import coop_measure  # noqa: E402

REF = "mibz2-b3"
AA = "mibz2-b3-aa"
PRIMARY = "zmcd-u10-b1"
# the co-primary, worker-matched accounting (PROTOCOL.md "Two accountings")
CO = ("zmcd-u10", "mibz2")
PAIRS = [
    (AA, REF),
    (PRIMARY, REF),
    ("zmcd-u9-b1", REF),
    ("zmcd-u9-b1", PRIMARY),
    ("zmcd-u10", "mibz2"),
    ("mibz2", REF),
]


def iqr_over_median(xs):
    """The interquartile range over the median."""
    q = statistics.quantiles(xs, n=4)
    return (q[2] - q[0]) / statistics.median(xs)


def score(plan, records):
    """Per-T pair statistics and flags of one verified panel (PROTOCOL.md)."""
    samples = coop_measure.verify_grid(plan, records)
    by = {}
    for s in samples:
        by.setdefault((s["threads"], s["arm"]), {})[s["round"]] = s
    threads = plan["measure"]["threads"]
    corpus = next(iter(plan["measure"]["files"]))
    out = {"corpus": corpus, "rounds": None, "cells": {}}
    for t in threads:
        cell = {}
        ref = by[(t, REF)]
        rounds = sorted(ref)
        out["rounds"] = len(rounds)
        cell["ref_wall_iqr_over_median"] = iqr_over_median([ref[r]["wall"] for r in rounds])
        for arm in {a for a, _ in PAIRS} | {b for _, b in PAIRS}:
            runs = by[(t, arm)]
            cell[f"median:{arm}"] = {
                "wall": statistics.median(runs[r]["wall"] for r in rounds),
                "cpu": statistics.median(runs[r]["cpu"] for r in rounds),
                "rss_kb": statistics.median(runs[r]["rss_kb"] for r in rounds),
            }
        for x, r in PAIRS:
            ratios = [by[(t, x)][k]["wall"] / by[(t, r)][k]["wall"] for k in rounds]
            gm, lo, hi = coop_decoder.geo_ci(ratios)
            cell[f"{x}/{r}"] = {
                "gm": gm,
                "lo": lo,
                "hi": hi,
                "below_one": sum(v < 1 for v in ratios),
                "rss_ratio": cell[f"median:{x}"]["rss_kb"] / cell[f"median:{r}"]["rss_kb"],
                "cpu_ratio": cell[f"median:{x}"]["cpu"] / cell[f"median:{r}"]["cpu"],
            }
        aa = cell[f"{AA}/{REF}"]
        cell["valid"] = (
            0.98 <= aa["gm"] <= 1.02
            and aa["lo"] <= 1.0 <= aa["hi"]
            and cell["ref_wall_iqr_over_median"] <= 0.20
        )
        p = cell[f"{PRIMARY}/{REF}"]
        c = cell[f"{CO[0]}/{CO[1]}"]
        if not cell["valid"]:
            cell["primary"] = "INVALID"
        elif p["hi"] < 0.98 and c["hi"] < 0.98:
            cell["primary"] = "TRANSFERS"
        elif p["lo"] > 1.02 and c["lo"] > 1.02:
            cell["primary"] = "HARM"
        else:
            cell["primary"] = "NEUTRAL"
        cell["guard_harm"] = cell["valid"] and (p["lo"] > 1.03 or c["lo"] > 1.03)
        cell["rss_harm"] = t >= 8 and p["rss_ratio"] > 1.05
        out["cells"][str(t)] = cell
    invalid = [int(t) for t, c in out["cells"].items() if not c["valid"]]
    out["invalid_threads"] = invalid
    out["transfers"] = [int(t) for t, c in out["cells"].items() if c["primary"] == "TRANSFERS"]
    out["harm"] = [int(t) for t, c in out["cells"].items() if c["primary"] == "HARM"]
    out["guard_harm"] = [int(t) for t, c in out["cells"].items() if c["guard_harm"]]
    out["rss_harm"] = [int(t) for t, c in out["cells"].items() if c["rss_harm"]]
    # crossover: the smallest T >= 4 such that neither it nor any larger T transfers (an
    # INVALID T counts as not transferring); None when the largest T transfers
    later = [t for t in threads if t >= 4]
    out["crossover"] = next(
        (t for t in later if all(u not in out["transfers"] for u in later if u >= t)), None
    )
    out["panel_invalid"] = len(invalid) > 2
    return out


def verdict(wiki, guards):
    """The U10 verdict from the Wikidata panel and the guard panels (PROTOCOL.md)."""
    if wiki["panel_invalid"]:
        return "INVALID"
    gh = any(g["guard_harm"] for g in guards)
    gu = any(g["panel_invalid"] for g in guards)
    t = set(wiki["transfers"])
    if {1, 8, 10} <= t and not gh and not gu and not wiki["rss_harm"]:
        return "TRANSFERS-BROAD"
    if t:
        return "TRANSFERS-SCOPED"
    return "DOES-NOT-TRANSFER"


def main(argv):
    """Score panels and print the JSON with the verdict.

    Usage: score.py WIKI_PLAN WIKI_BATCHES_GLOB [GUARD_PLAN GUARD_BATCHES_GLOB ...], where each
    glob names one cooperative.verify-accepted bundle's batch records in batch order.
    """
    import glob

    panels = []
    for plan_path, pattern in zip(argv[1::2], argv[2::2]):
        plan = json.loads(Path(plan_path).read_text())
        records = [json.loads(Path(p).read_text()) for p in sorted(glob.glob(pattern))]
        panels.append(score(plan, records))
    result = {"panels": panels, "verdict": verdict(panels[0], panels[1:])}
    json.dump(result, sys.stdout, indent=1, sort_keys=True, default=str)
    print()


if __name__ == "__main__":
    main(sys.argv)
