#!/usr/bin/env python3
"""Paired rotated fresh-process VM benchmark & scorer for direct-plan-finish-split."""
import argparse
import json
import math
import random
import subprocess
import statistics
import sys
from collections import defaultdict
from pathlib import Path


def t_crit_95(df: int) -> float:
    table = {
        1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
        8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
        15: 2.131, 19: 2.093, 23: 2.069, 29: 2.045,
    }
    if df in table:
        return table[df]
    return 1.96 + 2.4 / max(df, 1)


def gm_ratio_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mu = sum(logs) / n
    if n < 2:
        g = math.exp(mu)
        return g, g, g
    var = sum((x - mu) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    tc = t_crit_95(n - 1)
    return math.exp(mu), math.exp(mu - tc * se), math.exp(mu + tc * se)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("exe")
    ap.add_argument("corpus")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--rounds", type=int, default=8)
    ap.add_argument("--seed", type=int, default=20261226)
    ap.add_argument("--arms", required=True, help="comma-separated arm[:arg]")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    arms = []
    for spec in args.arms.split(","):
        if ":" in spec:
            a, v = spec.split(":", 1)
            arms.append((spec, a, int(v)))
        else:
            arms.append((spec, spec, 0))

    rng = random.Random(args.seed)
    rows = []
    ref_len = None
    ref_hash = None

    for rnd in range(args.rounds):
        order = arms[:]
        rng.shuffle(order)
        for label, arm, arg in order:
            cmd = [args.exe, "run", args.corpus, arm, str(args.workers), str(arg)]
            out = subprocess.check_output(cmd, text=True).strip()
            rec = json.loads(out)
            if not rec["ok"]:
                raise RuntimeError(f"arm {label} failed on round {rnd}: {rec}")
            if ref_len is None:
                ref_len = rec["out_len"]
                ref_hash = rec["fnv64"]
            elif rec["out_len"] != ref_len or rec["fnv64"] != ref_hash:
                raise RuntimeError(f"PARITY FAIL on {label} round {rnd}: {rec} vs {(ref_len, ref_hash)}")
            rec["round"] = rnd
            rec["label"] = label
            rows.append(rec)

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(json.dumps(r) for r in rows) + "\n")

    by_arm = defaultdict(dict)
    for r in rows:
        by_arm[r["label"]][r["round"]] = r

    base_label = arms[0][0]
    base_rounds = by_arm[base_label]
    print(f"corpus={Path(args.corpus).name} workers={args.workers} rounds={args.rounds} out={ref_len} hash={ref_hash}")
    print(f"{'arm':20s} | {'api_ms':>7s} {'ratio [95% CI]':>24s} | {'cpu_ms':>7s} {'user':>6s} {'sys':>5s} {'busy':>4s} | {'minflt':>7s} {'rss_M':>6s} {'drop':>5s}")
    print("-" * 116)
    for label, _, _ in arms:
        gs = [by_arm[label][rnd] for rnd in range(args.rounds)]
        api_med = statistics.median(x["api_ms"] for x in gs)
        cpu_med = statistics.median(x["cpu_ms"] for x in gs)
        usr_med = statistics.median(x["user_ms"] for x in gs)
        sys_med = statistics.median(x["sys_ms"] for x in gs)
        flt_med = statistics.median(x["minflt"] for x in gs)
        rss_med = statistics.median(x["rss_kb"] / 1024.0 for x in gs)
        drp_med = statistics.median(x["drop_ms"] for x in gs)
        busy = cpu_med / api_med if api_med > 0 else 0.0
        if label == base_label:
            rat_s = f"{'1.000 [base]':>24s}"
        else:
            ratios = [by_arm[label][rnd]["api_ms"] / base_rounds[rnd]["api_ms"] for rnd in range(args.rounds)]
            g, lo, hi = gm_ratio_ci(ratios)
            rat_s = f"{g:5.3f} [{lo:5.3f}, {hi:5.3f}]"
        print(f"{label:20s} | {api_med:7.2f} {rat_s:>24s} | {cpu_med:7.1f} {usr_med:6.1f} {sys_med:5.1f} {busy:4.2f} | {flt_med:7.0f} {rss_med:6.1f} {drp_med:5.1f}")


if __name__ == "__main__":
    main()
