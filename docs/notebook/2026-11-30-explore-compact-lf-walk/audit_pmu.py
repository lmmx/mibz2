#!/usr/bin/env python3
"""Recompute verified PMU summaries and implied L2/DRAM bandwidths from 93df8c47 and 60b963b4."""

import hashlib
import io
import json
import statistics
import subprocess
import tarfile
from collections import defaultdict

BUNDLES = [
    ("93df8c47", "text-walk-l3/run-20261130T065145Z.tar.gz"),
    ("60b963b4", "text-walk-snoop/run-20261130T102024Z.tar.gz"),
]

for rev, path in BUNDLES:
    raw = subprocess.check_output(["git", "show", f"{rev}:{path}"])
    sha = hashlib.sha256(raw).hexdigest()
    want = subprocess.check_output(["git", "show", f"{rev}:{path}.sha256"]).decode().split()[0]
    assert sha == want, f"sha mismatch for {rev}:{path}: {sha} != {want}"
    print(f"VERIFIED {rev} {path} sha256={sha}")
    tf = tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz")
    run = path.split("/")[1][:-7]
    rows = [
        json.loads(line)
        for line in tf.extractfile(f"{run}/counters.jsonl").read().decode().splitlines()
    ]
    by_g = defaultdict(lambda: defaultdict(list))
    for r in rows:
        by_g[(r["arm"], r["threads"])][r["group"]].append(r)
    for key in sorted(by_g):
        g = by_g[key]
        out = g[0][0]["out"]
        wall_med = statistics.median([r["wall"] for rs in g.values() for r in rs])
        l1m = statistics.median([r["counts"]["L1-dcache-load-misses"][0] / out for r in g[1]])
        llcm = statistics.median([r["counts"]["LLC-load-misses"][0] / out for r in g[1]])
        smem = statistics.median(
            [r["counts"]["cycle_activity.stalls_mem_any"][0] / out for r in g[2]]
        )
        sl3 = statistics.median(
            [r["counts"]["cycle_activity.stalls_l3_miss"][0] / out for r in g[2]]
        )
        ghz = statistics.median(
            [r["counts"]["cycles"][0] / (r["counts"]["task-clock"][0] * 1e6) for r in g[3]]
        )
        conc = statistics.median(
            [(r["counts"]["task-clock"][0] / 1000.0) / r["wall"] for r in g[3]]
        )
        line = (
            f"  {key[0]:15s} {key[1]:2d}c | wall={wall_med * 1000:5.2f}ms "
            f"conc={conc:.2f} GHz={ghz:.3f} | L1m={l1m:.3f} LLCm={llcm:.4f} "
            f"| mem_st={smem:.2f} l3_st={sl3:.2f} non_l3={smem - sl3:.2f}"
        )
        if 7 in g:
            l2m = statistics.median([r["counts"]["l2_miss"][0] / out for r in g[7]])
            rfo = statistics.median([r["counts"]["l2_rfo_miss"][0] / out for r in g[7]])
            ddr = statistics.median([r["counts"]["offcore_ddr"][0] / out for r in g[6]])
            occ = statistics.median([r["counts"]["offcore_ddr_occupancy"][0] / out for r in g[6]])
            lat = occ / ddr
            l2_bw = (out / wall_med) * l2m * 64 / 1e9
            l3_frac = llcm / ddr
            est_dram = l2_bw * l3_frac
            line += (
                f" | l2m={l2m:.3f} rfo={rfo:.3f} ddr={ddr:.4f} lat={lat:.0f}c "
                f"| L2_BW={l2_bw:.1f}GB/s LLCm/ddr={l3_frac:.3f} est_DRAM={est_dram:.1f}GB/s"
            )
        print(line)
