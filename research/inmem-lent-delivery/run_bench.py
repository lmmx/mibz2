#!/usr/bin/env python3
"""Paired benchmark runner for D (default) and J (JCC32) layouts, pinned 4c_4t (taskset -c 0-3).

Runs alternating paired rounds across arms, computes median wall ms, GB/s, CPU ms, peak RSS,
and paired geometric-mean ratio with 95% t-interval.
"""
from __future__ import annotations

import json
import math
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORP = ROOT / "corpora"

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447,
    7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179,
    14: 2.145, 15: 2.131, 19: 2.093, 20: 2.086,
}


def geomean_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mu = sum(logs) / n
    if n < 2:
        g = math.exp(mu)
        return g, g, g
    var = sum((x - mu) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 1.96 + 2.4 / max(n - 1, 1))
    return math.exp(mu), math.exp(mu - t * se), math.exp(mu + t * se)


def run_arm(exe: Path, arm: str, path: Path, threads: int, rounds: int, cpus: str) -> list[dict]:
    cmd = ["taskset", "-c", cpus, str(exe), arm, str(path), str(threads), str(rounds)]
    out = subprocess.check_output(cmd, text=True)
    return [json.loads(line) for line in out.strip().splitlines() if line.strip()]


def summarize(rows: list[dict], skip: int = 1) -> dict:
    # Skip round 0 warmup if rounds > 1
    data = rows[skip:] if len(rows) > skip else rows
    walls = [r["wall_ms"] for r in data]
    cpus = [r["cpu_ms"] for r in data]
    gbps = [r["gbps"] for r in data]
    rss = max(r["rss_kb"] for r in rows)
    extra = data[-1].get("extra", "")
    tag = rows[0]["tag"]
    nbytes = rows[0]["bytes"]
    return {
        "n": len(data),
        "bytes": nbytes,
        "tag": tag,
        "med_ms": statistics.median(walls),
        "min_ms": min(walls),
        "max_ms": max(walls),
        "med_gbps": statistics.median(gbps),
        "med_cpu_ms": statistics.median(cpus),
        "peak_rss_mb": rss / 1024.0,
        "extra": extra,
    }


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("usage: run_bench.py <baseline|compare> [layout=D|J|both]")
    mode = sys.argv[1]
    layout = sys.argv[2] if len(sys.argv) > 2 else "both"
    layouts = ["D", "J"] if layout == "both" else [layout]

    if mode == "baseline":
        out_path = ROOT / "research/inmem-lent-delivery/baseline.jsonl"
        matrix = [
            # Primary repeated vs distinct + small/large
            ("wikidata.bz2", 4, 6, ["lent-hash", "lent-end", "read4m-hash", "read64k-hash", "par-fused-end", "direct-warm", "direct-fresh", "ring-placed", "mem-lent-hash"]),
            ("wikidata-x4.bz2", 4, 4, ["lent-hash", "lent-end", "read4m-hash", "par-fused-end", "direct-warm", "direct-fresh", "ring-placed"]),
            ("wd-dist-431b.bz2", 4, 5, ["lent-hash", "lent-end", "read4m-hash", "direct-warm"]),
            ("wikidata.bz2", 2, 5, ["lent-hash", "read4m-hash", "direct-warm"]),
            ("wikidata.bz2", 1, 4, ["lent-hash", "read4m-hash", "direct-warm"]),
            # Small repeated vs distinct
            ("wd-rep-1b.bz2", 4, 8, ["lent-hash", "direct-warm"]),
            ("wd-rep-4b.bz2", 4, 8, ["lent-hash", "direct-warm"]),
            ("wd-rep-8b.bz2", 4, 8, ["lent-hash", "direct-warm"]),
            ("wd-dist-4b.bz2", 4, 8, ["lent-hash", "direct-warm"]),
            ("wd-dist-8b.bz2", 4, 8, ["lent-hash", "direct-warm"]),
            # Guardrails & adversarial bounded RAM
            ("text.bz2", 4, 5, ["lent-hash", "read4m-hash", "direct-warm"]),
            ("records.bz2", 4, 5, ["lent-hash", "read4m-hash", "direct-warm"]),
            ("random.bz2", 4, 5, ["lent-hash", "read4m-hash", "direct-warm"]),
            ("runs.bz2", 4, 5, ["lent-hash", "read4m-hash", "direct-warm"]),
            ("pattern.bz2", 4, 5, ["lent-hash", "read4m-hash", "direct-warm"]),
            ("onebyte.bz2", 4, 5, ["lent-hash", "read4m-hash", "direct-warm"]),
        ]
        all_rows = []
        for lay in layouts:
            exe = ROOT / f"research/inmem-lent-delivery/probe/target-{lay}/release/inmem-probe"
            print(f"\n=== BASELINE LAYOUT {lay} (pinned 0-3) ===")
            for fname, threads, rounds, arms in matrix:
                path = CORP / fname
                cpus = ",".join(str(i) for i in range(max(threads, 1)))
                ref_tag = None
                print(f"\n-- {fname} ({threads}T, cpus={cpus}, {rounds} rounds) --")
                for arm in arms:
                    rows = run_arm(exe, arm, path, threads, rounds, cpus)
                    for r in rows:
                        r["layout"] = lay
                        all_rows.append(r)
                    s = summarize(rows)
                    if ref_tag is None and "hash" in arm:
                        ref_tag = s["tag"]
                    elif ref_tag is not None and "hash" in arm and s["tag"] != ref_tag:
                        print(f"  ERROR: hash mismatch on {arm}: {s['tag']} != {ref_tag}", file=sys.stderr)
                        sys.exit(1)
                    print(
                        f"  {arm:16s} | {s['med_ms']:7.2f} ms ({s['med_gbps']:5.3f} GB/s) "
                        f"| cpu={s['med_cpu_ms']:6.0f} ms | rss={s['peak_rss_mb']:6.1f} MiB | {s['extra']}"
                    )
        out_path.write_text("\n".join(json.dumps(r) for r in all_rows) + "\n")
        print(f"\nWrote {len(all_rows)} rows to {out_path}")

    elif mode == "compare":
        stock_prefix = sys.argv[3] if len(sys.argv) > 3 else "stock"
        cand_prefix = sys.argv[4] if len(sys.argv) > 4 else "cand"
        out_path = ROOT / "research/inmem-lent-delivery/compare.jsonl"
        matrix = [
            ("wikidata.bz2", 4, 8, ["lent-hash", "lent-end", "read4m-hash", "read64k-hash", "par-fused-end"]),
            ("wikidata-x4.bz2", 4, 6, ["lent-hash", "lent-end", "read4m-hash", "par-fused-end"]),
            ("wd-dist-431b.bz2", 4, 6, ["lent-hash", "lent-end", "read4m-hash"]),
            ("wd-dist-1724b.bz2", 4, 4, ["lent-hash", "read4m-hash"]),
            ("wikidata.bz2", 2, 6, ["lent-hash", "read4m-hash"]),
            ("wikidata.bz2", 1, 5, ["lent-hash", "read4m-hash"]),
            ("tiny-1b.bz2", 4, 10, ["lent-hash", "read4m-hash"]),
            ("wd-rep-1b.bz2", 4, 10, ["lent-hash"]),
            ("wd-rep-2b.bz2", 4, 10, ["lent-hash"]),
            ("wd-rep-4b.bz2", 4, 10, ["lent-hash"]),
            ("wd-rep-8b.bz2", 4, 10, ["lent-hash"]),
            ("wd-dist-2b.bz2", 4, 10, ["lent-hash"]),
            ("wd-dist-4b.bz2", 4, 10, ["lent-hash"]),
            ("wd-dist-8b.bz2", 4, 10, ["lent-hash"]),
            ("text.bz2", 4, 6, ["lent-hash", "read4m-hash"]),
            ("records.bz2", 4, 6, ["lent-hash", "read4m-hash"]),
            ("random.bz2", 4, 6, ["lent-hash", "read4m-hash"]),
            ("runs.bz2", 4, 6, ["lent-hash", "read4m-hash"]),
            ("pattern.bz2", 4, 6, ["lent-hash", "read4m-hash"]),
            ("onebyte.bz2", 4, 6, ["lent-hash", "read4m-hash"]),
        ]
        all_rows = []
        for lay in layouts:
            s_exe = ROOT / f"research/inmem-lent-delivery/probe/target-{stock_prefix}-{lay}/release/inmem-probe"
            c_exe = ROOT / f"research/inmem-lent-delivery/probe/target-{cand_prefix}-{lay}/release/inmem-probe"
            print(f"\n=== COMPARE {cand_prefix} vs {stock_prefix} LAYOUT {lay} ===")
            print(f"  {'file':20s} {'T':>2s} {'arm':14s} | {'stock':>7s} {'cand':>7s} | {'ratio [95% CI]':24s} | {'rss s->c':14s} | {'cpu s->c'}")
            print("  " + "-" * 112)
            for fname, threads, rounds, arms in matrix:
                path = CORP / fname
                cpus = ",".join(str(i) for i in range(max(threads, 1)))
                for arm in arms:
                    s_rows, c_rows = [], []
                    # Interleave single-round runs? Faster and cleaner: alternating full invocations
                    # of 1 warm + 1 round? Actually do 2 interleaved halves for thermal balance.
                    h1 = rounds // 2
                    h2 = rounds - h1
                    sr1 = run_arm(s_exe, arm, path, threads, h1, cpus)
                    cr1 = run_arm(c_exe, arm, path, threads, h1, cpus)
                    cr2 = run_arm(c_exe, arm, path, threads, h2, cpus)
                    sr2 = run_arm(s_exe, arm, path, threads, h2, cpus)
                    s_rows = sr1 + sr2
                    c_rows = cr1 + cr2
                    for r in s_rows:
                        r["layout"] = lay; r["side"] = stock_prefix; all_rows.append(r)
                    for r in c_rows:
                        r["layout"] = lay; r["side"] = cand_prefix; all_rows.append(r)
                    assert s_rows[0]["tag"] == c_rows[0]["tag"], f"TAG MISMATCH {fname} {arm}: {s_rows[0]['tag']} != {c_rows[0]['tag']}"
                    # Drop round 0 of each invocation
                    ss = [r for r in s_rows if r["round"] > 0]
                    cs = [r for r in c_rows if r["round"] > 0]
                    ratios = [c["wall_ms"] / s["wall_ms"] for s, c in zip(ss, cs)]
                    gm, lo, hi = geomean_ci(ratios)
                    s_med = statistics.median(r["wall_ms"] for r in ss)
                    c_med = statistics.median(r["wall_ms"] for r in cs)
                    s_rss = max(r["rss_kb"] for r in s_rows) / 1024.0
                    c_rss = max(r["rss_kb"] for r in c_rows) / 1024.0
                    s_cpu = statistics.median(r["cpu_ms"] for r in ss)
                    c_cpu = statistics.median(r["cpu_ms"] for r in cs)
                    print(
                        f"  {fname:20s} {threads:2d} {arm:14s} | {s_med:7.2f} {c_med:7.2f} | "
                        f"{gm:.4f} [{lo:.4f}, {hi:.4f}] | {s_rss:5.1f}->{c_rss:5.1f} MiB | {s_cpu:5.0f}->{c_cpu:5.0f}"
                    )
        out_path.write_text("\n".join(json.dumps(r) for r in all_rows) + "\n")
        print(f"\nWrote {len(all_rows)} rows to {out_path}")
    else:
        sys.exit(f"unknown mode: {mode}")


if __name__ == "__main__":
    main()
