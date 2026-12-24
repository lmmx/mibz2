#!/usr/bin/env python3
"""Recompute the conditional CPU bound from immutable archived observations.

No builds or timings. Fetch origin evidence first; --check compares summary.json.
"""

import hashlib
import io
import json
import math
from pathlib import Path
import statistics
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def blob(spec):
    return subprocess.check_output(["git", "-C", str(ROOT), "show", spec])


def bundle(rev, path, member):
    rev = subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", rev], text=True).strip()
    raw = blob(f"{rev}:{path}")
    digest = hashlib.sha256(raw).hexdigest()
    assert digest == blob(f"{rev}:{path}.sha256").decode().split()[0]
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        rows = [json.loads(line) for line in archive.extractfile(member) if line.strip()]
    assert all(row["termination"] == "success" for row in rows)
    return rows, {"commit": rev, "path": path, "sha256": digest, "rows": len(rows)}


def ratio(rows, key):
    pairs = {(row["round"], row["variant"]): row for row in rows}
    assert len(pairs) == 32
    assert all(
        (pairs[i, "base"]["position"] < pairs[i, "head"]["position"]) == (i % 2 == 0)
        for i in range(16)
    )
    logs = [math.log(pairs[i, "head"][key] / pairs[i, "base"][key]) for i in range(16)]
    mean = statistics.mean(logs)
    half = 2.131449545559323 * statistics.stdev(logs) / math.sqrt(16)
    return [round(math.exp(value), 6) for value in (mean, mean - half, mean + half)]


def audit():
    scratch, scratch_source = bundle(
        "485aec45ba6d388533975f85dcb82989d57ce646",
        "segmented-scratch/run-20261130T180042Z.tar.gz",
        "run-20261130T180042Z/runs.jsonl",
    )
    capacity, capacity_source = bundle(
        "9b1d9dc2d2042e2f6c4fe0015edbe8ba536cffc8",
        "recalibrate-0523-r3/run-20261130T232347Z.tar.gz",
        "run-20261130T232347Z/pinned.jsonl",
    )
    cells = {}
    for corpus in ("text", "pattern", "records", "random"):
        rows = [r for r in scratch if r["corpus"] == corpus and r["threads"] == 8]
        assert len({(r["out"], r["hash"]) for r in rows}) == 1
        assert all(r["perf_multiplexed"] == [] and r["perf_ctl_errors"] == [] for r in rows)
        cells[corpus] = {
            key: ratio(rows, key)
            for key in ("wall", "cpu", "task_clock_s", "cycles", "instructions")
        }
    plans = {}
    for arm in sorted({r["arm"] for r in capacity}):
        rows = [
            r
            for r in capacity
            if r["corpus"] == "wikidata-x4" and r["threads"] == 10 and r["arm"] == arm
        ]
        if not rows:
            continue
        assert len(rows) == 12
        assert all(r["cpus"] == "0,1,2,3,4,5,6,7,8,9" for r in rows)
        assert {r["out"] for r in rows} == {838800784}
        wall = statistics.median(r["wall"] for r in rows)
        cpu = statistics.median(r["cpu"] for r in rows)
        plans[arm] = {
            "wall_ms": round(wall * 1000, 4),
            "cpu_ms": round(cpu * 1000, 4),
            "cpu_over_10_ms": round(cpu * 100, 4),
            "utilisation": round(cpu / (10 * wall), 6),
        }
    ref = plans["mibz2-occ-8-32"]
    target_wall_ms = 838800784 / 1e10 * 1000
    return {
        "sources": [scratch_source, capacity_source],
        "scratch_8t_paired_gm_ci": cells,
        "wikidata_x4_pinned_10_core_plans": plans,
        "reference_conditional_bounds": {
            "target_wall_ms": target_wall_ms,
            "target_cpu_ms_at_full_utilisation": target_wall_ms * 10,
            "target_cpu_ratio_at_full_utilisation": round(target_wall_ms * 10 / ref["cpu_ms"], 6),
            "fixed_cpu_wall_reduction_fraction": round(1 - ref["utilisation"], 6),
        },
    }


if __name__ == "__main__":
    encoded = json.dumps(audit(), indent=2, sort_keys=True) + "\n"
    if "--check" in sys.argv:
        assert (HERE / "summary.json").read_text() == encoded
        print("PASS: two bundle hashes, 200 selected raw rows, and summary agree")
    else:
        (HERE / "summary.json").write_text(encoded)
