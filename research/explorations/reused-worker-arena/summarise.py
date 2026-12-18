#!/usr/bin/env python3
"""Summarise the VM timing (PREDICTION.md's statistic and rule).

    python3 summarise.py results/vm-timing.jsonl [results/vm-timing-amend1.jsonl ...]

Per (build, corpus, arm, threads, round): the median of the repeat calls (call >= 1). Cells:
the median over rounds. Ratios: within a round, then the median over rounds. `dwall` is wall
less the driver's serial scan (equal to wall for the shipped arms, which report scan 0).
"""

import json
import statistics
import sys
from collections import defaultdict

FLOOR = 1.085


def main() -> None:
    per = defaultdict(list)
    for path in sys.argv[1:]:
        for line in open(path):
            r = json.loads(line)
            if r["call"] == 0:
                continue
            if not r["ok"]:
                sys.exit(f"failed call: {r}")
            key = (path, r["build"], r["file"], r["arm"], r["threads"], r["round"])
            per[key].append(r)
    cells = defaultdict(dict)  # (src, build, file, arm, t) -> round -> measures
    for (src, b, f, a, t, rnd), rs in per.items():
        med = lambda k: statistics.median(k(r) for r in rs)
        cells[(src, b, f, a, t)][rnd] = {
            "wall": med(lambda r: r["wall_ms"]),
            "dwall": med(lambda r: r["wall_ms"] - r["scan_ms"]),
            "scan": med(lambda r: r["scan_ms"]),
            "cpu": med(lambda r: r["user_ms"] + r["sys_ms"]),
            "user": med(lambda r: r["user_ms"]),
            "sys": med(lambda r: r["sys_ms"]),
            "flt": med(lambda r: r["minflt"]),
            "bytes": rs[0]["bytes"],
        }

    def cell(src, b, f, a, t, k):
        v = [d[k] for d in cells.get((src, b, f, a, t), {}).values()]
        return statistics.median(v) if v else float("nan")

    def ratio(src, b, f, a1, a2, t, k="dwall"):
        c1, c2 = cells.get((src, b, f, a1, t), {}), cells.get((src, b, f, a2, t), {})
        v = [c1[r][k] / c2[r][k] for r in c1 if r in c2]
        return statistics.median(v) if v else float("nan")

    srcs = sorted({k[0] for k in cells})
    for src in srcs:
        keys = sorted({k[1:] for k in cells if k[0] == src})
        builds = sorted({k[0] for k in keys})
        files = sorted({k[1] for k in keys})
        arms = []
        for k in keys:
            if k[2] not in arms:
                arms.append(k[2])
        threads = sorted({k[3] for k in keys})
        print(f"## {src}\n")
        for b in builds:
            for f in files:
                print(f"### {f}, {b} build (repeat calls; median over rounds)\n")
                print("| arm | T | wall ms | decode wall ms | scan ms | CPU ms | system ms | minor faults | GB/s (decode wall) |")
                print("|---|--:|--:|--:|--:|--:|--:|--:|--:|")
                for a in arms:
                    for t in threads:
                        g = lambda k: cell(src, b, f, a, t, k)
                        if g("wall") != g("wall"):
                            continue
                        print(
                            f"| {a} | {t} | {g('wall'):.1f} | {g('dwall'):.1f} | {g('scan'):.1f} | {g('cpu'):.1f}"
                            f" | {g('sys'):.1f} | {g('flt'):.0f} | {g('bytes') / g('dwall') / 1e6:.3f} |"
                        )
                print()
                others = [a for a in arms if a != "arena"]
                print("Paired ratios against `arena` (other / arena; decode wall for driver arms, wall for shipped; CPU)\n")
                print("| T | " + " | ".join(f"{a} wall | {a} CPU" for a in others) + " |")
                print("|--:|" + "--:|--:|" * len(others))
                for t in threads:
                    cols = []
                    for a in others:
                        k = "dwall" if a in ("fresh", "fresh-keep", "cold", "arena4") else "wall"
                        cols.append(f"{ratio(src, b, f, a, 'arena', t, k):.4f} | {ratio(src, b, f, a, 'arena', t, 'cpu'):.4f}")
                    print(f"| {t} | " + " | ".join(cols) + " |")
                print()
                # shipped-route context
                if "into-reuse" in arms and "par" in arms:
                    print("Shipped routes: " + ", ".join(
                        f"T{t} into-reuse/par {ratio(src, b, f, 'into-reuse', 'par', t, 'wall'):.4f}"
                        f" into-fresh/par {ratio(src, b, f, 'into-fresh', 'par', t, 'wall'):.4f}"
                        for t in threads) + "\n")
        # the frozen early-kill rule, for each fresh comparator present
        for comp in ("fresh", "fresh-keep"):
            if comp not in arms:
                continue
            worst = []
            for b in builds:
                for f in files:
                    for t in (1, 4):
                        if t in threads:
                            worst.append((ratio(src, b, f, "arena", comp, t), b, f, t))
            kill = [w for w in worst if w[0] > FLOOR]
            print(
                f"Early-kill rule (`arena` slower than `{comp}` by more than 8.5% at 1 or 4 workers): "
                + ("KILL " + str(kill) if kill else "not met (screen passes)")
                + f"; arena/{comp} decode wall across cells: "
                + ", ".join(f"{b} {f} T{t} {v:.3f}" for v, b, f, t in worst)
                + "\n"
            )


if __name__ == "__main__":
    main()
