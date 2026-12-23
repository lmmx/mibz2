#!/usr/bin/env python3
"""Paired 95% intervals of a bench-elimination-chain-i9 bundle (claim v6-in-context readback).

For every runs-*.jsonl: the geometric mean of the rounds' paired cand/base wall ratios with its
95% t-interval (bench/report.py's convention), the median ratio, the per-pair sd of the log
ratio, and the smallest difference 80% power would detect at two-sided 0.05 with that n. Then
the perf stat counters at 1T: ratio of means with a Welch 95% interval.

    python3 -I intervals.py RUN_DIR
"""
import glob, json, math, os, statistics as st, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "i9"))
from score import t975, welch  # noqa: E402

d = sys.argv[1]
for f in sorted(glob.glob(os.path.join(d, "runs-*.jsonl"))):
    R = {}
    for line in open(f):
        x = json.loads(line)
        a = "base" if "base" in x["arm"] else "cand"
        R.setdefault(x["round"], {})[a] = x["wall"]
    lr = [math.log(v["cand"] / v["base"]) for v in R.values() if len(v) == 2]
    n, m, s = len(lr), st.mean(lr), st.stdev(lr)
    h = t975(n - 1) * s / math.sqrt(n)
    print(f"{os.path.basename(f)[5:-6]:22s} n={n:2d} geo={math.exp(m):.4f} [{math.exp(m - h):.4f}, {math.exp(m + h):.4f}]"
          f" median={math.exp(st.median(lr)):.4f} sd(log)={100 * s:.2f}% mde80={100 * 2.8 * s / math.sqrt(n):.2f}%")
for b in ("default", "jcc32"):
    for ev in ("cycles", "instructions", "ld_blocks.store_forward"):
        v = {}
        for arm in ("base", "cand"):
            v[arm] = []
            for csv in sorted(glob.glob(os.path.join(d, "perf", f"{b}-{arm}-*.csv"))):
                for line in open(csv):
                    p = line.split(",")
                    if len(p) > 2 and p[2] == ev and p[0].isdigit():
                        v[arm].append(float(p[0]))
        w = welch(v["base"], v["cand"])
        if w:
            print(f"perf {b} {ev}: base {st.mean(v['base']) / 1e6:.1f}M cand {st.mean(v['cand']) / 1e6:.1f}M"
                  f" (n={len(v['base'])}/{len(v['cand'])}) ratio {w[0]:.4f} [{w[1]:.4f}, {w[2]:.4f}]")
