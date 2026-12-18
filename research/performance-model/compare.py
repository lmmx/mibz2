"""Compare the committed predictions with the measured release steps.

    python3 -I research/performance-model/compare.py > research/performance-model/comparison.tsv

Written after predictions.tsv was pushed (9a2ff28f). For each cell: the model's call and ratio,
the measured step, wall ratio and 95% interval (releases.tsv), whether the call matches, whether
the predicted ratio lies inside the interval, and the CPU ratios beside each other.
"""

import csv
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RELEASES = HERE.parents[1] / "docs/journal/2026-12-17-performance-model-proposal/releases.tsv"


def main():
    measured = {}
    with open(RELEASES) as fh:
        reader = csv.reader(fh, delimiter="\t")
        next(reader)
        for r in reader:
            measured[(r[0], int(r[2]))] = r
    cols = [
        "release",
        "threads",
        "call",
        "step",
        "match",
        "ratio_pred",
        "ratio_meas",
        "lo",
        "hi",
        "inside_ci",
        "cpu_pred",
        "cpu_meas",
        "binds_new",
        "kappa_new",
    ]
    print("\t".join(cols))
    hits = total = inside = 0
    gains = []
    misses = []
    with open(HERE / "predictions.tsv") as fh:
        for p in csv.DictReader(fh, delimiter="\t"):
            m = measured[(p["release"], int(p["threads"]))]
            ratio, lo, hi, cpu, step = float(m[5]), float(m[6]), float(m[7]), float(m[8]), m[11]
            pr = float(p["ratio"])
            ok = p["call"] == step
            ins = lo <= pr <= hi
            hits += ok
            inside += ins
            total += 1
            if step == "faster":
                gains.append((f"{p['release']}@{p['threads']}", pr, ratio))
            if not ok:
                misses.append(
                    f"{p['release']}@{p['threads']}: called {p['call']} ({pr:.3f}), measured {step} {ratio:.3f} [{lo:.3f}, {hi:.3f}]"
                )
            print(
                "\t".join(
                    str(x)
                    for x in [
                        p["release"],
                        p["threads"],
                        p["call"],
                        step,
                        "hit" if ok else "MISS",
                        f"{pr:.3f}",
                        f"{ratio:.3f}",
                        f"{lo:.3f}",
                        f"{hi:.3f}",
                        "yes" if ins else "no",
                        p["cpu_ratio"],
                        f"{cpu:.3f}",
                        p["binds_new"],
                        p["kappa_new"],
                    ]
                )
            )
    print(
        f"# calls matching the measured step: {hits}/{total}; predicted ratio inside the 95% interval: {inside}/{total}",
        file=sys.stderr,
    )
    for miss in misses:
        print(f"# MISS {miss}", file=sys.stderr)
    print("# the measured gains, predicted against measured gain (1 - ratio):", file=sys.stderr)
    for cell, pr, ratio in gains:
        print(
            f"#   {cell}: predicted {1 - pr:+.3f}, measured {1 - ratio:+.3f}, "
            f"predicted / measured {(1 - pr) / (1 - ratio):.2f}",
            file=sys.stderr,
        )
    print(
        f"# rank correlation of predicted with measured gain over these {len(gains)} cells: "
        f"{spearman([g[1] for g in gains], [g[2] for g in gains]):.2f}",
        file=sys.stderr,
    )


def spearman(a, b):
    def ranks(x):
        order = sorted(range(len(x)), key=lambda i: x[i])
        r = [0.0] * len(x)
        for k, i in enumerate(order):
            r[i] = float(k)
        return r

    ra, rb = ranks(a), ranks(b)
    n = len(a)
    return 1 - 6 * sum((x - y) ** 2 for x, y in zip(ra, rb)) / (n * (n * n - 1))


if __name__ == "__main__":
    main()
