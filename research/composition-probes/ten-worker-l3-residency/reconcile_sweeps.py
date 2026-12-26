#!/usr/bin/env python3
"""Reconcile archived i9 worker-count sweeps from 0.5.33..0.5.38 into one verified table."""
import glob, json, statistics

print("## Reconciled i9-10900K Worker-Count Sweeps (Wikidata x1 & x4)")
print()
print("### 1. Public `decode_parallel` (Wikidata x1, fresh 209,700,196 B, `release-decode-parallel`)")
print("Pinned 1 CPU/core for T=1..10 (`shared_cores=false` -> StreamDecoder fallback!); unpinned `cpus=all` for T=12..20 (`placed::contiguous` direct 10W).")
print()
print("| T | cpus | 0.5.33 api/cpu | 0.5.35 api/cpu | 0.5.36 api/cpu | 0.5.37 api/cpu | 0.5.38 api/cpu | 0.5.38 runq | 0.5.38 rss |")
print("|--:|---|---|---|---|---|---|--:|--:|")
for t in [1, 2, 4, 8, 10, 12, 16, 20]:
    cols = [str(t)]
    cpus = ""
    runq = rss = ""
    for ver in ["0.5.33", "0.5.35", "0.5.36", "0.5.37", "0.5.38"]:
        paths = glob.glob(f"bench/release-decode-parallel/*-{ver}/runs.jsonl")
        rows = [json.loads(l) for l in open(paths[0])] if paths else []
        rs = [r for r in rows if r["threads"] == t and r["arm"] == "mibz2-whole"]
        if rs:
            api = statistics.median(r["api_s"] * 1000 for r in rs)
            cpu = statistics.median(r["cpu"] * 1000 for r in rs)
            if ver == "0.5.38":
                cpus = rs[0]["cpus"]
                runq = f"{statistics.median(r['runq_s']*1000 for r in rs):.1f} ms"
                rss = f"{statistics.median(r['rss_kb']/1024 for r in rs):.1f} M"
            if ver == "0.5.33":
                cols.append(cpus if False else f"{api:.1f} / {cpu:.0f}")
            else:
                cols.append(f"{api:.1f} / {cpu:.0f}")
        else:
            cols.append("—")
    print(f"| {cols[0]} | `{cpus}` | {' | '.join(cols[1:])} | {runq} | {rss} |")

print()
print("### 2. `BzReader::parallel` (Wikidata x1, streaming reused output, `release-scaling` 0.5.38)")
print()
print("| T | cpus | wall ms | cpu ms | cpu/wall | cpu vs 1T | speedup | rss |")
print("|--:|---|--:|--:|--:|--:|--:|--:|")
rows = [json.loads(l) for l in open(glob.glob("bench/release-scaling/*-0.5.38/runs.jsonl")[0])]
base_cpu = None
base_wall = None
for t in [1, 2, 4, 8, 10, 12, 16, 20]:
    rs = [r for r in rows if r["threads"] == t and r["arm"] == "mibz2"]
    w = statistics.median(r["wall"] * 1000 for r in rs)
    c = statistics.median(r["cpu"] * 1000 for r in rs)
    rss = statistics.median(r["rss_kb"] / 1024 for r in rs)
    if t == 1:
        base_cpu, base_wall = c, w
    print(f"| {t} | `{rs[0]['cpus']}` | {w:.2f} | {c:.1f} | {c/w:.2f} | {c/base_cpu:.3f}x | {base_wall/w:.2f}x | {rss:.1f} M |")

print()
print("### 3. In-memory reader `par_fused` (`wikidata-x4.bz2`, 838,800,784 B, 0.5.38, zero fresh-output faults)")
print()
print("| T | inmem_lent MB/s | implied ms | MB/s per worker | scaling vs 1T | vs 1T/worker | inmem MB/s |")
print("|--:|--:|--:|--:|--:|--:|--:|")
cells = json.load(open(glob.glob("bench/release-in-memory/*-0.5.38/cells.json")[0]))
x4 = [c for c in cells if c["corpus"] == "wikidata-x4"]
b1 = [c for c in x4 if c["threads"] == 1][0]["mbps"]["inmem_lent"]
for c in x4:
    t = c["threads"]
    il = c["mbps"]["inmem_lent"]
    im = c["mbps"]["inmem"]
    ms = 838.800784e6 / (il * 1e6) * 1e3
    per_w = il / t
    print(f"| {t} | {il:.1f} | {ms:.2f} | {per_w:.1f} | {il/b1:.2f}x | {(per_w/b1 - 1)*100:+.1f}% | {im:.1f} |")
