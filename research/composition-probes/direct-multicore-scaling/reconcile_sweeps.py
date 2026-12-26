#!/usr/bin/env python3
"""Offline reconciliation of archived physical i9 traces committed in the repo.

Reads:
  - bench/release-decode-parallel-x4/*/evidence.tar.gz (10T & 20T fresh Wikidata x4 history)
  - research/explorations/stage-counters-i9/readback/summary-smt.tsv (clock-invariant cycle scaling)

Outputs exact medians, ratios, and stage-by-stage 10t_direct / 1t cycle ratios.
"""
import csv
import glob
import json
import os
import statistics
import tarfile


def print_release_x4_history():
    print("=== Release History: decode_parallel Wikidata x4 (838,800,784 B fresh, i9-10900K) ===")
    print(f"{'dir':28s} {'commit':8s} {'10T api_ms':>10s} {'10T GB/s':>8s} {'10T cpu_ms':>10s} {'20T api_ms':>10s} {'rss_MB':>7s} {'n':>3s}")
    for d in sorted(glob.glob("bench/release-decode-parallel-x4/*/")):
        src_path = os.path.join(d, "source.json")
        tar_path = os.path.join(d, "evidence.tar.gz")
        if not (os.path.exists(src_path) and os.path.exists(tar_path)):
            continue
        meta = json.load(open(src_path))
        commit = meta["commits"][0][:8]
        with tarfile.open(tar_path) as tf:
            names = [n for n in tf.getnames() if n.endswith("/runs.jsonl") and "recorded" not in n]
            if not names:
                continue
            rows = [json.loads(l) for l in tf.extractfile(names[0]).read().decode().splitlines() if l.strip()]
        r10 = [r for r in rows if r["corpus"] == "wikidata-x4" and r["threads"] == 10 and r["arm"] == "mibz2-whole"]
        r20 = [r for r in rows if r["corpus"] == "wikidata-x4" and r["threads"] == 20 and r["arm"] == "mibz2-whole"]
        if not r10:
            continue
        api10 = statistics.median([r["api_s"] * 1000 for r in r10])
        cpu10 = statistics.median([r["cpu"] * 1000 for r in r10])
        rss10 = statistics.median([r["rss_kb"] / 1024 for r in r10])
        api20 = statistics.median([r["api_s"] * 1000 for r in r20]) if r20 else float("nan")
        gbs = 838_800_784 / (api10 * 1e6)
        print(f"{os.path.basename(d.rstrip('/')):28s} {commit:8s} {api10:10.2f} {gbs:8.3f} {cpu10:10.1f} {api20:10.2f} {rss10:7.1f} {len(r10):3d}")
    print()


def print_stage_cycle_scaling():
    path = "research/explorations/stage-counters-i9/readback/summary-smt.tsv"
    print("=== Clock-invariant cycle scaling: stage-counters-i9 (v0.5.33, default, Wikidata x4) ===")
    data = {}
    with open(path) as f:
        for row in csv.DictReader(f, delimiter="\t"):
            if row["build"] == "default" and row["role_group"] == "all":
                data[(row["mode"], row["stage"])] = row
    stages = [
        "magic_scan",
        "huffman_scan",
        "mtf_rle2",
        "pass1",
        "induction",
        "wiring",
        "chase_or_walk",
        "fallback_bwt",
        "spelling",
        "rle1",
        "crc",
        "other_overhead",
    ]
    print(f"{'stage':16s} {'1t cyc(M)':>10s} {'10t_dir(M)':>10s} {'dir/1t':>7s} {'dCyc(M)':>9s} {'1t BE%':>7s} {'10t BE%':>8s} {'10t IPC':>8s}")
    for st in stages:
        r1 = data.get(("1t", st))
        rd = data.get(("10t_direct", st))
        if not (r1 and rd):
            continue
        c1 = float(r1["cycles_med"]) / 1e6
        cd = float(rd["cycles_med"]) / 1e6
        ratio = cd / c1 if c1 > 0 else float("inf")
        print(
            f"{st:16s} {c1:10.1f} {cd:10.1f} {ratio:7.3f}x {cd-c1:+9.1f} "
            f"{float(r1['be_bound_pct']):7.1f} {float(rd['be_bound_pct']):8.1f} {float(rd['ipc_med']):8.2f}"
        )


if __name__ == "__main__":
    print_release_x4_history()
    print_stage_cycle_scaling()
