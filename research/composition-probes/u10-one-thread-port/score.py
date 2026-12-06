#!/usr/bin/env python3
"""Frozen scorer for decoder-composition--u10-one-thread-port (PHYSICAL.md "Scoring").

    python3 score.py WIKI_PLAN 'WIKI_BATCHES*' TEXT_PLAN 'TEXT_BATCHES*' RUNS_PLAN 'RUNS_BATCHES*'

Each PLAN is a registered bench/cooperative/bench-u10port-*.json at the ready pin; each glob
names the batch records of a final evidence bundle that bench/cooperative.py verify accepted.
Prints one JSON object with per-pair statistics, validity, flags and the verdict. Written and
frozen before any physical data.
"""

from __future__ import annotations

import glob
import json
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))

import coop_decoder  # noqa: E402  (geo_ci: the existing paired-ratio interval)
import coop_measure  # noqa: E402

REF, AA, CAND, OPEN, READER = "seq-cells", "seq-cells-aa", "seq-routed", "seq-open", "mibz2"
PAIRS = [(AA, REF), (CAND, REF), (OPEN, REF), (CAND, OPEN), (READER, REF)]


def iqr_over_median(xs):
    """The interquartile range over the median."""
    q = statistics.quantiles(xs, n=4)
    return (q[2] - q[0]) / statistics.median(xs)


def score(plan, records, kind):
    """Pair statistics and flags of one verified single-corpus panel at one thread."""
    samples = coop_measure.verify_grid(plan, records)
    by = {}
    for s in samples:
        by.setdefault(s["arm"], {})[s["round"]] = s
    rounds = sorted(by[REF])
    out = {"kind": kind, "corpus": next(iter(plan["measure"]["files"])), "rounds": len(rounds)}
    out["ref_wall_iqr_over_median"] = iqr_over_median([by[REF][r]["wall"] for r in rounds])
    med = {}
    for arm in by:
        med[arm] = {
            k: statistics.median(by[arm][r][k] for r in rounds) for k in ("wall", "cpu", "rss_kb")
        }
    out["medians"] = med
    for x, r in PAIRS:
        ratios = [by[x][k]["wall"] / by[r][k]["wall"] for k in rounds]
        gm, lo, hi = coop_decoder.geo_ci(ratios)
        out[f"{x}/{r}"] = {
            "gm": gm,
            "lo": lo,
            "hi": hi,
            "below_one": sum(v < 1 for v in ratios),
            "rss_ratio": med[x]["rss_kb"] / med[r]["rss_kb"],
            "cpu_ratio": med[x]["cpu"] / med[r]["cpu"],
        }
    aa = out[f"{AA}/{REF}"]
    band = 0.03 if kind == "runs" else 0.02
    out["valid"] = (
        1 - band <= aa["gm"] <= 1 + band
        and aa["lo"] <= 1.0 <= aa["hi"]
        and out["ref_wall_iqr_over_median"] <= 0.20
    )
    c = out[f"{CAND}/{REF}"]
    if kind == "wiki":
        if not out["valid"]:
            out["primary"] = "INVALID"
        elif c["hi"] < 0.98:
            out["primary"] = "TRANSFERS"
        elif c["lo"] > 1.02:
            out["primary"] = "HARM"
        else:
            out["primary"] = "NEUTRAL"
    else:
        out["guard_harm"] = out["valid"] and c["lo"] > (1.03 if kind == "runs" else 1.02)
    out["rss_harm"] = c["rss_ratio"] > 1.05
    return out


def verdict(wiki, guards):
    """The verdict and its named flags from the Wikidata panel and the guards (PHYSICAL.md)."""
    if wiki["primary"] == "INVALID":
        return "INVALID", []
    if wiki["primary"] != "TRANSFERS":
        return wiki["primary"], []
    named = [f"GUARD-HARM:{g['kind']}" for g in guards if g["guard_harm"]]
    named += [f"GUARD-INVALID:{g['kind']}" for g in guards if not g["valid"]]
    named += [f"RSS-HARM:{p['kind']}" for p in [wiki, *guards] if p["rss_harm"]]
    return ("TRANSFERS-GUARDED" if named else "TRANSFERS"), named


def main(argv):
    """Score the three panels and print the JSON with the verdict."""
    kinds = ["wiki", "text", "runs"]
    assert len(argv) == 7, __doc__
    panels = []
    for kind, plan_path, pattern in zip(kinds, argv[1::2], argv[2::2]):
        plan = json.loads(Path(plan_path).read_text())
        records = [json.loads(Path(p).read_text()) for p in sorted(glob.glob(pattern))]
        panels.append(score(plan, records, kind))
    v, named = verdict(panels[0], panels[1:])
    json.dump(
        {"panels": panels, "verdict": v, "named": named}, sys.stdout, indent=1, sort_keys=True
    )
    print()


if __name__ == "__main__":
    main(sys.argv)
