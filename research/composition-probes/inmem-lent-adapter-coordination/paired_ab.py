#!/usr/bin/env python3
"""Paired alternating A/B comparison (AB/BA) with gmean ratio and 95% t-interval."""
import json
import math
import os
import statistics
import subprocess
import sys
from pathlib import Path

# 95% two-sided t critical values (df = n - 1)
T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
    15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}


def geo_ci(ratios):
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mu = sum(logs) / n
    if n < 2:
        g = math.exp(mu)
        return g, g, g
    var = sum((x - mu) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 1.96)
    return math.exp(mu), math.exp(mu - t * se), math.exp(mu + t * se)


def run_once(exe, mode, threads, corpus, cond, x4=True):
    env = os.environ.copy()
    env["PROBE_CONDITION"] = cond
    env["PROBE_X4"] = "1" if x4 else "0"
    out = subprocess.check_output(
        [str(exe), mode, str(threads), str(corpus), "1"],
        env=env,
        text=True,
    )
    rows = [json.loads(l) for l in out.strip().splitlines() if l.strip()]
    return rows[-1]


def main():
    base_exe = Path(sys.argv[1])
    cand_exe = Path(sys.argv[2])
    corpus = Path(sys.argv[3])
    threads = int(sys.argv[4])
    rounds = int(sys.argv[5])
    out_path = Path(sys.argv[6]) if len(sys.argv) > 6 else None
    modes = sys.argv[7].split(",") if len(sys.argv) > 7 else ["internal_ep", "public_ep", "public_hash"]
    conds = sys.argv[8].split(",") if len(sys.argv) > 8 else ["fresh", "warm"]

    records = []
    print(f"| mode | cond | n | base cpu | cand cpu | cpu gmean [95% CI] | base wall | cand wall | wall gmean [95% CI] | rss ratio |")
    print(f"|---|---|---:|---:|---:|---|---:|---:|---|---:|")
    for cond in conds:
        for mode in modes:
            b_rows, c_rows = [], []
            for r in range(rounds):
                if r % 2 == 0:
                    b = run_once(base_exe, mode, threads, corpus, cond)
                    c = run_once(cand_exe, mode, threads, corpus, cond)
                else:
                    c = run_once(cand_exe, mode, threads, corpus, cond)
                    b = run_once(base_exe, mode, threads, corpus, cond)
                assert b["bytes"] == c["bytes"] and b["blocks"] == c["blocks"] and b["ends"] == c["ends"]
                assert b["hash"] == c["hash"] and not b["fallback"] and not c["fallback"]
                b_rows.append(b)
                c_rows.append(c)
                records.append({"mode": mode, "cond": cond, "round": r, "base": b, "cand": c})
            cpu_g, cpu_lo, cpu_hi = geo_ci([c["cpu_ms"] / b["cpu_ms"] for b, c in zip(b_rows, c_rows)])
            wall_g, wall_lo, wall_hi = geo_ci([c["wall_ms"] / b["wall_ms"] for b, c in zip(b_rows, c_rows)])
            rss_r = statistics.median(c["rss_kb"] for c in c_rows) / statistics.median(b["rss_kb"] for b in b_rows)
            print(
                f"| `{mode}` | {cond} | {rounds} | "
                f"{statistics.median(b['cpu_ms'] for b in b_rows):.1f} | "
                f"{statistics.median(c['cpu_ms'] for c in c_rows):.1f} | "
                f"{cpu_g:.4f} [{cpu_lo:.4f}, {cpu_hi:.4f}] | "
                f"{statistics.median(b['wall_ms'] for b in b_rows):.1f} | "
                f"{statistics.median(c['wall_ms'] for c in c_rows):.1f} | "
                f"{wall_g:.4f} [{wall_lo:.4f}, {wall_hi:.4f}] | {rss_r:.4f} |"
            )

    if out_path:
        out_path.parent.mkdir(parents=True, exist_ok=True)
        with out_path.open("w") as f:
            for rec in records:
                f.write(json.dumps(rec) + "\n")


if __name__ == "__main__":
    main()
