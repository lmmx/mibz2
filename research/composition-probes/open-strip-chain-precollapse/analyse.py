#!/usr/bin/env python3
"""Paired ratio analysis with deterministic bootstrap 95% CI for open-strip-chain-precollapse."""
import json
import math
import random
import statistics
import sys
from pathlib import Path


def paired_stats(ctrl_vals, cand_vals, seed=20261217, n_boot=10000):
    assert len(ctrl_vals) == len(cand_vals) and len(ctrl_vals) > 0
    ratios = [b / a for a, b in zip(ctrl_vals, cand_vals)]
    med = statistics.median(ratios)
    wins = sum(1 for r in ratios if r < 1.0)
    rng = random.Random(seed)
    n = len(ratios)
    boots = []
    for _ in range(n_boot):
        sample = [ratios[rng.randrange(n)] for _ in range(n)]
        boots.append(statistics.median(sample))
    boots.sort()
    lo = boots[int(0.025 * n_boot)]
    hi = boots[int(0.975 * n_boot)]
    return {
        "n": n,
        "ctrl_med": statistics.median(ctrl_vals),
        "cand_med": statistics.median(cand_vals),
        "ratio": med,
        "ci_lo": lo,
        "ci_hi": hi,
        "wins": wins,
    }


def main():
    if len(sys.argv) < 2:
        sys.exit("usage: analyse.py <paired.jsonl> [ctrl_arm]")
    path = Path(sys.argv[1])
    ctrl_arm = sys.argv[2] if len(sys.argv) > 2 else "Q"
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    by_arm = {}
    for r in rows:
        by_arm.setdefault(r["arm"], []).append(r)
    if ctrl_arm not in by_arm:
        sys.exit(f"control arm {ctrl_arm!r} not found in {list(by_arm)}")
    ctrl = by_arm[ctrl_arm]
    print(f"File: {path} (control={ctrl_arm}, rounds={len(ctrl)})")
    for arm, vals in by_arm.items():
        if arm == ctrl_arm:
            c_api = statistics.median(r["api_us"] / 1e3 for r in vals)
            c_cpu = statistics.median(r["cpu_ms"] for r in vals)
            c_rss = max(r["vmhwm_kb"] for r in vals)
            print(f"  {arm:12s} (CTRL): api={c_api:7.2f} ms | cpu={c_cpu:7.2f} ms | max_hwm={c_rss} KiB")
            continue
        api = paired_stats([r["api_us"] / 1e3 for r in ctrl], [r["api_us"] / 1e3 for r in vals])
        cpu = paired_stats([r["cpu_ms"] for r in ctrl], [r["cpu_ms"] for r in vals])
        rss = max(r["vmhwm_kb"] for r in vals) / max(r["vmhwm_kb"] for r in ctrl)
        print(
            f"  {arm:12s}: api={api['cand_med']:7.2f} ms ({api['ratio']:.4f} [{api['ci_lo']:.4f}, {api['ci_hi']:.4f}], {api['wins']}/{api['n']} wins)"
            f" | cpu={cpu['cand_med']:7.2f} ms ({cpu['ratio']:.4f} [{cpu['ci_lo']:.4f}, {cpu['ci_hi']:.4f}], {cpu['wins']}/{cpu['n']} wins)"
            f" | hwm={rss:.4f}x"
        )


if __name__ == "__main__":
    main()
