"""Reproducible paired benchmark & Callgrind harness for fused-huff-rle2-mtf-acquisition."""

import json
import math
import statistics
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "fused-huff-rle2-mtf-acquisition"
BIN = OUT / "driver_stock"
CORP = OUT / "corpora"


def run_driver(args):
    """Invoke driver_stock and parse key=value metrics from stdout."""
    out = subprocess.check_output([str(BIN), *map(str, args)], text=True).strip()
    kv = {}
    for tok in out.split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            kv[k] = v
    return kv


def exact_binomial_ci95(ratios):
    """Exact order-statistic 95% confidence interval for the median (sign test)."""
    xs = sorted(ratios)
    n = len(xs)
    # Find largest k such that sum_{i=0}^{k-1} C(n, i) / 2^n <= 0.025
    lo_idx = 0
    cum = 0.0
    for k in range(n):
        p = math.comb(n, k) / (2**n)
        if cum + p <= 0.025:
            cum += p
            lo_idx = k + 1
        else:
            break
    hi_idx = n - 1 - lo_idx
    return xs[lo_idx], xs[hi_idx]


def run_paired(label, arms, cmd_fn, rounds, ctrl="s0"):
    """Run alternating paired rounds across arms and compute median ratios and exact 95% CIs."""
    print(f"\n=== {label} (n={rounds} alternating) ===", flush=True)
    raw = {a: [] for a in arms}
    for r in range(rounds):
        order = arms if r % 2 == 0 else list(reversed(arms))
        for a in order:
            kv = run_driver(cmd_fn(a))
            raw[a].append(
                {
                    "cpu_ms": float(kv["cpu_ms"]),
                    "wall_ms": float(kv["wall_ms"]),
                    "sys_ms": float(kv.get("sys_ms", 0.0)),
                    "rss_kib": int(kv["rss_kib"]),
                    "scan_ms": float(kv.get("scan_ms", 0.0)),
                    "work_ms": float(kv.get("work_ms", 0.0)),
                    "handover_b": int(kv.get("handover_b", 0)),
                    "steps": int(kv.get("steps", 0)),
                    "fold": kv.get("fold", ""),
                }
            )
    summary = {}
    ctrl_cpus = [x["cpu_ms"] for x in raw[ctrl]]
    ctrl_walls = [x["wall_ms"] for x in raw[ctrl]]
    for a in arms:
        cpus = [x["cpu_ms"] for x in raw[a]]
        walls = [x["wall_ms"] for x in raw[a]]
        rsss = [x["rss_kib"] for x in raw[a]]
        cpu_ratios = [cpus[i] / ctrl_cpus[i] for i in range(rounds)]
        wall_ratios = [walls[i] / ctrl_walls[i] for i in range(rounds)]
        ci_lo, ci_hi = exact_binomial_ci95(cpu_ratios)
        wins = sum(1 for x in cpu_ratios if x < 1.0)
        med_cpu = statistics.median(cpus)
        med_wall = statistics.median(walls)
        med_rss = statistics.median(rsss)
        med_ratio = statistics.median(cpu_ratios)
        med_wratio = statistics.median(wall_ratios)
        med_scan = statistics.median(x["scan_ms"] for x in raw[a])
        med_work = statistics.median(x["work_ms"] for x in raw[a])
        handover_b = raw[a][0]["handover_b"]
        summary[a] = {
            "med_cpu_ms": round(med_cpu, 3),
            "med_wall_ms": round(med_wall, 3),
            "med_rss_kib": int(med_rss),
            "paired_cpu_ratio": round(med_ratio, 4),
            "paired_cpu_ci95": [round(ci_lo, 4), round(ci_hi, 4)],
            "paired_wall_ratio": round(med_wratio, 4),
            "wins": wins,
            "n": rounds,
            "med_scan_ms": round(med_scan, 3),
            "med_work_ms": round(med_work, 3),
            "handover_b": handover_b,
            "cpu_samples": [round(x, 3) for x in cpus],
        }
        extra = f" scan={med_scan:.2f} work={med_work:.2f}" if med_scan > 0 else ""
        print(
            f"  {a:6} cpu={med_cpu:7.2f} ms ({med_ratio:.4f}x [{ci_lo:.4f}, {ci_hi:.4f}] {wins}/{rounds}) "
            f"wall={med_wall:7.2f} ms ({med_wratio:.4f}x) rss={med_rss:7.0f} KiB{extra}",
            flush=True,
        )
    return summary


def main():
    """Execute the full paired benchmark matrix and write results.json."""
    results = {}

    # 1. Stage-level (paid entropy + RLE2 + MTF -> Runs/ll)
    results["stage_wikidata"] = run_paired(
        "Stage: wikidata.bz2 (2 iters/sample)",
        ["s0", "f1", "f2a", "f2b10", "f2b11"],
        lambda a: ["stage", a, CORP / "wikidata.bz2", 2],
        rounds=9,
    )
    for corpus, iters in [("text.bz2", 4), ("records.bz2", 4), ("random.bz2", 4), ("runs.bz2", 8)]:
        results[f"stage_{corpus[:-4]}"] = run_paired(
            f"Stage: {corpus} ({iters} iters/sample)",
            ["s0", "f1", "f2b10"],
            lambda a, c=corpus, it=iters: ["stage", a, CORP / c, it],
            rounds=7,
        )

    # 2. Whole-decoder sequential (seq)
    results["seq_wikidata"] = run_paired(
        "Seq: wikidata.bz2 (1 iter/sample)",
        ["s0", "f1", "f2a", "f2b10", "f2b11", "f3"],
        lambda a: ["seq", a, CORP / "wikidata.bz2", 1],
        rounds=7,
    )
    for corpus, iters in [("text.bz2", 2), ("records.bz2", 2), ("random.bz2", 2), ("runs.bz2", 4)]:
        results[f"seq_{corpus[:-4]}"] = run_paired(
            f"Seq: {corpus} ({iters} iters/sample)",
            ["s0", "f1", "f3"],
            lambda a, c=corpus, it=iters: ["seq", a, CORP / c, it],
            rounds=7,
        )

    # 3. BzReader composition (w=1 and w=2)
    for w in [1, 2]:
        results[f"bz_w{w}_wikidata"] = run_paired(
            f"BzReader w={w}: wikidata.bz2",
            ["s0", "f1", "f2b10"],
            lambda a, w=w: ["bz", a, w, CORP / "wikidata.bz2", 1],
            rounds=7,
        )

    # 4. Pooled (PSHL) composition on wikidata.bz2 (w=1, w=2; win=2, win=4)
    for w, win in [(1, 2), (2, 2), (2, 4)]:
        results[f"pool_w{w}_win{win}_wikidata"] = run_paired(
            f"Pool (PSHL) w={w} win={win}: wikidata.bz2",
            ["s0", "f1", "f2b10", "f3"],
            lambda a, w=w, win=win: ["pool", a, w, win, CORP / "wikidata.bz2", 1],
            rounds=7,
        )

    # 5. Pooled (PSHL) on wikidata_x4.bz2 (838.8 MB decoded, w=2, win=2 and win=4, n=5)
    for win in [2, 4]:
        results[f"pool_w2_win{win}_wikidata_x4"] = run_paired(
            f"Pool (PSHL) w=2 win={win}: wikidata_x4.bz2 (838.8 MB)",
            ["s0", "f1", "f3"],
            lambda a, win=win: ["pool", a, 2, win, CORP / "wikidata_x4.bz2", 1],
            rounds=5,
        )

    out_json = PROBE_DIR / "results.json"
    out_json.write_text(json.dumps(results, indent=2) + "\n")
    print(f"\nSaved complete paired results to {out_json}", flush=True)


if __name__ == "__main__":
    main()
