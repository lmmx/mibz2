#!/usr/bin/env python3
"""Paired median ratio & 95% bootstrap CI analyzer for openlf-obstruction-dmtf-v2-compose."""

import csv
import math
import random
import statistics
import sys
from collections import defaultdict
from pathlib import Path


def bootstrap_ci(vals, n_boot=10000, seed=23912392):
    rng = random.Random(seed)
    k = len(vals)
    meds = []
    for _ in range(n_boot):
        samp = [vals[rng.randrange(k)] for _ in range(k)]
        meds.append(statistics.median(samp))
    meds.sort()
    return meds[int(0.025 * n_boot)], meds[int(0.975 * n_boot)]


def iqr_ratio(vals):
    if len(vals) < 4:
        return 0.0
    qs = statistics.quantiles(vals, n=4)
    med = statistics.median(vals)
    return (qs[2] - qs[0]) / med if med > 0 else 0.0


def load_tsv(path: Path):
    rows = defaultdict(lambda: defaultdict(dict))
    bytes_map = {}
    with path.open() as f:
        r = csv.DictReader(f, delimiter="\t")
        for row in r:
            key = (row["corpus"], int(row["threads"]))
            rd = int(row["round"])
            arm = row["arm"]
            rows[key][arm][rd] = (float(row["cpu_ms"]), float(row["wall_ms"]))
            bytes_map[key] = int(row["bytes"])
    return rows, bytes_map


def summarize(path: Path, base_arms):
    rows, bytes_map = load_tsv(path)
    print(f"=== {path.name} ===")
    for (corpus, threads), arms_map in sorted(rows.items()):
        nbytes = bytes_map[(corpus, threads)]
        print(f"\n[{corpus} t={threads} ({nbytes / 1e6:.2f} MB)]")
        hdr = f"{'arm':<22} {'cpu_ms':>8} {'iqr_c':>6} {'MB/s_c':>7} {'wall_ms':>8} {'iqr_w':>6} {'MB/s_w':>7}"
        for b in base_arms:
            if b in arms_map:
                hdr += f" | {'vs ' + b:<25}"
        print(hdr)
        print("-" * len(hdr))
        for arm, rmap in arms_map.items():
            rds = sorted(rmap.keys())
            cpus = [rmap[r][0] for r in rds]
            walls = [rmap[r][1] for r in rds]
            mc = statistics.median(cpus)
            mw = statistics.median(walls)
            ic = iqr_ratio(cpus)
            iw = iqr_ratio(walls)
            mb_c = (nbytes / 1e6) / (mc / 1e3) if mc > 0 else 0.0
            mb_w = (nbytes / 1e6) / (mw / 1e3) if mw > 0 else 0.0
            line = f"{arm:<22} {mc:8.2f} {ic:6.3f} {mb_c:7.1f} {mw:8.2f} {iw:6.3f} {mb_w:7.1f}"
            for b in base_arms:
                if b not in arms_map:
                    continue
                if arm == b:
                    line += f" | {'1.0000 (base)':<25}"
                    continue
                bmap = arms_map[b]
                shared = sorted(set(rmap.keys()) & set(bmap.keys()))
                ratios = [rmap[r][0] / bmap[r][0] for r in shared]
                med = statistics.median(ratios)
                lo, hi = bootstrap_ci(ratios)
                wins = sum(1 for x in ratios if x < 1.0)
                line += f" | {med:.4f} [{lo:.3f},{hi:.3f}] {wins}/{len(shared)}"
            print(line)


if __name__ == "__main__":
    bases = sys.argv[1].split(",")
    for p in sys.argv[2:]:
        summarize(Path(p), bases)
