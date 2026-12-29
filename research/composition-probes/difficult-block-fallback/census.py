#!/usr/bin/env python3
"""Reproduce the census table from results/blocks.tsv.gz: census.py"""
import csv
import gzip
import math
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
GROUPS = {
    "round 0": ["round0"],
    "round 1": ["round1"],
    "round 2": ["round2"],
    "all windows": ["round0", "round1", "round2"],
    "first 60 MiB": ["head60"],
    "enwiki articles": ["enwiki"],
    "truthy N-Triples": ["truthy"],
    "lexemes JSON": ["lexemes"],
}


def upper(k, n):
    """One-sided 95% Clopper-Pearson upper bound on k of n."""
    if k == n:
        return 1.0
    lo, hi = k / n, 1.0
    for _ in range(60):
        p = (lo + hi) / 2
        cdf = sum(
            math.exp(math.lgamma(n + 1) - math.lgamma(i + 1) - math.lgamma(n - i + 1)
                     + i * math.log(p) + (n - i) * math.log1p(-p))
            for i in range(k + 1)
        )
        lo, hi = (p, hi) if cdf > 0.05 else (lo, p)
    return hi


with gzip.open(HERE / "results/blocks.tsv.gz", "rt") as f:
    rows = list(csv.DictReader(f, delimiter="\t"))
print("group\twindows\tfull\tover_cap\trn_out\tcapture_declined\tupper95_over_cap_%\tupper95_windows_over_cap_%"
      "\tmean_m/n\tp90\tmax\tms_program\tms_other\tother_time_%\ttime_m/n>=0.20_%\tscanned_r/n>=0.15")
for name, parts in GROUPS.items():
    mine = [r for r in rows if r["group"] in parts]
    total = sum(float(r["plan_us"]) + float(r["finish_us"]) for r in mine)
    full = []
    for r in mine:
        n = int(r["n"])
        if n >= 65_536:
            full.append((r["window"], int(r["records"]) / n, int(r["m"]) / n, r["program"] == "1",
                         float(r["plan_us"]) + float(r["finish_us"])))
    other = [b for b in full if not b[3]]
    rn = [b for b in other if not 1 / 64 <= b[1] < 0.21]
    cap = [b for b in other if b not in rn and b[2] > 0.27]
    windows = {b[0] for b in full}
    ms = sorted(b[2] for b in full)
    program = [b[4] for b in full if b[3]]
    print("\t".join(map(str, [
        name, len(windows), len(full), len(cap), len(rn), len(other) - len(rn) - len(cap),
        f"{100 * upper(len(cap), len(full)):.3f}",
        f"{100 * upper(len({b[0] for b in cap}), len(windows)):.2f}",
        f"{sum(ms) / len(ms):.4f}", f"{ms[int(0.9 * len(ms))]:.3f}", f"{ms[-1]:.4f}",
        f"{sum(program) / max(1, len(program)) / 1e3:.2f}",
        f"{sum(b[4] for b in other) / max(1, len(other)) / 1e3:.2f}",
        f"{100 * sum(b[4] for b in other) / total:.2f}",
        f"{100 * sum(b[4] for b in full if b[2] >= 0.2) / total:.1f}",
        sum(0.15 <= b[1] < 0.21 for b in full),
    ])))
