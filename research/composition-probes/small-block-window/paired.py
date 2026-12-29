"""Paired decode timings of one `ab` binary under different environments.

paired.py AB THREADS ROUNDS FILE base: small:MIBZ2_SMALL=1

One decode a process, arm order rotated and reversed; every output hash must agree. Prints
each arm against the first: geometric mean ratio with a 95% t interval, and peak memory.
"""

import json
import math
import os
import statistics as st
import subprocess
import sys

# two-sided 95% t quantile, by rounds
T95 = {9: 2.306, 10: 2.262, 12: 2.201, 15: 2.145, 20: 2.093, 25: 2.064, 30: 2.045}


def main() -> None:
    """Time the arms and print their ratios."""
    ab, threads, rounds, path = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
    arms = []
    for arg in sys.argv[5:]:
        name, _, env = arg.partition(":")
        arms.append((name, dict(kv.split("=") for kv in env.split(",") if kv)))

    def run(env: dict[str, str]) -> dict:
        done = subprocess.run(
            [ab, "child", "mibz2", threads, path],
            env={**os.environ, **env},
            capture_output=True,
            text=True,
            check=True,
        )
        row = json.loads(done.stdout.splitlines()[-1])
        assert not row["err"], row
        return row

    rows: dict[str, list[dict]] = {name: [] for name, _ in arms}
    for _, env in arms:  # one warm-up each, not kept
        run(env)
    for i in range(rounds):
        k = i % len(arms)
        order = arms[k:] + arms[:k]
        for name, env in reversed(order) if i % 2 else order:
            rows[name].append(run(env))
    assert len({r["hash"] for v in rows.values() for r in v}) == 1, "outputs differ"

    base = rows[arms[0][0]]
    for name, _ in arms:
        cells = []
        for key in ("wall", "cpu"):
            logs = [math.log(x[key] / a[key]) for a, x in zip(base, rows[name])]
            mean = st.mean(logs)
            half = T95[rounds] * st.stdev(logs) / rounds**0.5
            lo, hi = math.exp(mean - half), math.exp(mean + half)
            cells.append(f"{key} {math.exp(mean):.3f} [{lo:.3f}, {hi:.3f}]")
        rss = st.median(r["rss_kb"] for r in rows[name]) / st.median(r["rss_kb"] for r in base)
        print(f"T={threads} {os.path.basename(path):13} {name:8}", *cells, f"rss {rss:.3f}")


main()
