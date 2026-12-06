#!/usr/bin/env python3
"""Score the U9/U10 i9 transfer by the rule frozen in REGISTRATION.md (before any data).

    python3 score.py BUNDLE_DIR_OR_TARBALL [--plan bench/cooperative/<recipe>.json]
    python3 score.py --samples samples.json --plan PLAN      (a flat sample list)

Reads the final cooperative bundle's batch-NNNN.json records, re-checks the grid with
bench/coop_measure.verify_grid when the plan is given, pairs every arm with its reference by
global round at each thread count, and prints the verdict table. Nothing here is tuned after
the data: thresholds, references and the bootstrap seed are the registration's.
"""

from __future__ import annotations

import argparse
import json
import math
import random
import statistics
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SEED = 2499
RESAMPLES = 10000
AA_BAND = 0.03  # A/A median paired ratio within [0.97, 1.03]
MATERIAL = 0.03  # a transfer or reversal must also move the geometric mean by 3%
RSS_LIMIT = 1.10
GUARD_LIMIT = 1.05

SHIP, AA, C3, C4 = "C0_ship", "C0_ship_AA", "C3_2485_m3_ovl", "C4_2487_v7_smart"
U9, U10, NATIVE = "U9_ovl_clamped_aos6_L16", "U10_ovl_clamped_aos4_L16", "mibz2"


def name(arm):
    return arm.split("@", 1)[0]


def load_samples(src):
    src = Path(src)
    if src.is_file() and src.suffixes[-2:] == [".tar", ".gz"]:
        tmp = Path(tempfile.mkdtemp())
        with tarfile.open(src) as t:
            t.extractall(tmp, filter="data")
        src = tmp
    records = sorted(src.rglob("batch-[0-9][0-9][0-9][0-9].json"))
    if not records:
        sys.exit(f"no batch records under {src}")
    return [json.loads(p.read_text()) for p in records]


def geo(xs):
    return math.exp(statistics.fmean(math.log(x) for x in xs))


def boot_ci(ratios, rng):
    logs = [math.log(x) for x in ratios]
    n = len(logs)
    means = sorted(statistics.fmean(rng.choices(logs, k=n)) for _ in range(RESAMPLES))
    return math.exp(means[int(0.025 * RESAMPLES)]), math.exp(means[int(0.975 * RESAMPLES) - 1])


def paired(samples, arm, ref, t, key="wall"):
    by = {}
    for s in samples:
        if s["threads"] == t:
            by.setdefault(s["round"], {})[name(s["arm"])] = s[key]
    return [r[arm] / r[ref] for _, r in sorted(by.items()) if arm in r and ref in r]


def verdict(g, lo, hi):
    if hi < 1.0 and g <= 1 - MATERIAL:
        return "TRANSFERS"
    if lo > 1.0 and g >= 1 + MATERIAL:
        return "REVERSES"
    if hi < 1.0:
        return "SMALL-GAIN"
    if lo > 1.0:
        return "SMALL-LOSS"
    return "NULL"


def score(samples, guard=False):
    rng = random.Random(SEED)
    threads = sorted({s["threads"] for s in samples})
    arms = list(dict.fromkeys(name(s["arm"]) for s in samples))
    hashes = {s["hash"] for s in samples}
    out = {"hashes": len(hashes), "threads": threads, "cells": {}, "aa": {}, "rss": {}}
    print(f"output hashes across the grid: {len(hashes)} ({'one' if len(hashes) == 1 else 'DIFFER'})")
    valid = {}
    for t in threads:
        r = paired(samples, AA, SHIP, t)
        g, (lo, hi) = geo(r), boot_ci(r, rng)
        med = statistics.median(r)
        ok = 1 - AA_BAND <= med <= 1 + AA_BAND
        valid[t] = ok
        out["aa"][t] = {"median": med, "geo": g, "lo": lo, "hi": hi, "valid": ok, "n": len(r)}
        print(f"A/A t={t:>2}: median {med:.4f}; geo {g:.4f} [{lo:.4f}, {hi:.4f}] n={len(r)} {'VALID' if ok else 'INVALID'}")
    comparisons = (
        [(u, SHIP) for u in (U9, U10, C3, C4)]
        if guard
        else [(u, ref) for u in (U9, U10) for ref in (C4, SHIP, C3)] + [(U10, U9), (SHIP, NATIVE)]
    )
    print("\nwall paired ratios (geometric mean [95% bootstrap], wins/rounds):")
    for arm, ref in comparisons:
        if arm not in arms or ref not in arms:
            continue
        for t in threads:
            r = paired(samples, arm, ref, t)
            g, (lo, hi) = geo(r), boot_ci(r, rng)
            wins = sum(x < 1 for x in r)
            if not valid[t]:
                v = "GUARD-UNDECIDED" if guard and arm in (U9, U10) else "INVALID(A/A)"
            elif guard and arm not in (U9, U10):
                v = "CONTEXT"
            elif guard:
                v = "GUARD-HARM" if g >= GUARD_LIMIT and lo > 1.0 else "GUARD-OK"
            elif (arm, ref) == (U10, U9):
                v = "AOS4-BETTER" if hi < 1.0 else ("AOS6-BETTER" if lo > 1.0 else "EQUIVALENT")
            elif ref == NATIVE:
                v = "ANCHOR"
            else:
                v = verdict(g, lo, hi)
            cpu = geo(paired(samples, arm, ref, t, "cpu"))
            out["cells"][f"{arm}/{ref}@{t}"] = {
                "geo": g, "lo": lo, "hi": hi, "wins": wins, "n": len(r), "cpu_geo": cpu, "verdict": v
            }
            print(f"  {arm:>26} / {ref:<18} t={t:>2}: {g:.4f} [{lo:.4f}, {hi:.4f}] {wins:>2}/{len(r)}  cpu {cpu:.3f}  {v}")
    print("\npeak RSS (median rss_kb; ratio to C0_ship and C4):")
    for t in threads:
        med = {
            a: statistics.median(s["rss_kb"] for s in samples if s["threads"] == t and name(s["arm"]) == a)
            for a in arms
        }
        for a in arms:
            rs, r4 = med[a] / med[SHIP], (med[a] / med[C4] if C4 in med else float("nan"))
            harm = a in (U9, U10) and rs > RSS_LIMIT
            out["rss"][f"{a}@{t}"] = {"median_kb": med[a], "vs_ship": rs, "vs_c4": r4, "harm": harm}
            print(f"  t={t:>2} {a:>26}: {med[a]:>8.0f} KiB  /ship {rs:.3f}  /C4 {r4:.3f}{'  MEMORY-HARM' if harm else ''}")
    if not guard:
        out["answer"] = answer(out, threads)
        print(f"\nANSWER: {out['answer']}")
    return out


def answer(out, threads):
    """The registration's overall reading for each U arm (REGISTRATION.md, 'Overall')."""
    lines = []
    invalid = [t for t in threads if not out["aa"][t]["valid"]]
    if invalid:
        lines.append(f"UNDECIDED at {invalid} (A/A INVALID; not counted as non-transfer)")
    for u in (U9, U10):
        v = {t: out["cells"].get(f"{u}/{C4}@{t}", {}).get("verdict") for t in threads}
        transfers = [t for t in threads if v[t] == "TRANSFERS"]
        reverses = [t for t in threads if v[t] == "REVERSES"]
        harm = any(out["rss"].get(f"{u}@{t}", {}).get("harm") for t in threads)
        if reverses:
            word = f"REVERSES at {reverses}"
        elif len(transfers) >= 3 and any(t in transfers for t in (8, 10)) and not harm:
            word = f"TRANSFERS (at {transfers})"
        elif transfers:
            word = f"PARTIAL (transfers at {transfers} only)" + (" with MEMORY-HARM" if harm else "")
        else:
            word = "NO TRANSFER" + (" (memory harm)" if harm else "")
        lines.append(f"{u} vs C4: {word}")
    return "; ".join(lines)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("bundle", nargs="?")
    ap.add_argument("--samples")
    ap.add_argument("--plan")
    ap.add_argument("--json")
    a = ap.parse_args()
    plan = json.loads(Path(a.plan).read_text()) if a.plan else None
    if a.samples:
        samples = json.loads(Path(a.samples).read_text())
        if isinstance(samples, dict):
            samples = samples["samples"]
    else:
        records = load_samples(a.bundle)
        if plan:
            sys.path.insert(0, str(ROOT / "bench"))
            import coop_measure

            samples = coop_measure.verify_grid(plan, records)
            print(f"verify_grid: complete registered grid, {len(samples)} samples")
        else:
            samples = [s for r in records for s in r["samples"]]
    guard = len({s["file"] for s in samples}) == 1 and "text" in next(iter({s["file"] for s in samples}))
    out = score(samples, guard=guard)
    if a.json:
        Path(a.json).write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
