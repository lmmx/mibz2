#!/usr/bin/env python3
"""Score a bench-reused-worker-arena-i9 bundle: python3 score.py RUN_DIR

Per (build, arm, threads, rep): the repeat calls (1..CALLS-1) of the CALLS-call process give
wall, decode wall (wall less the driver's serial scan), CPU and minor faults (medians); the
core counters and memory-controller bytes per repeat call are (CALLS-call - 1-call) / (CALLS-1).
Cells take the median over reps; ratios are taken within a rep, then the median over reps.

The frozen rule (README.md beside this file): KEEP if `arena` / `fresh-keep` decode wall <= 0.915
at 7 and at 10 workers in both builds; otherwise KILL. Everything else is reported.
"""

import json
import re
import statistics
import sys
from collections import defaultdict
from pathlib import Path

FLOOR = 0.915
ARMS = ["arena", "fresh-keep", "fresh", "arena4", "par", "into-reuse", "into-fresh"]
BUILDS = ["default", "jcc32"]
THREADS = [1, 4, 7, 10]
UNIT = {"": 1.0, "B": 1.0, "KiB": 1024.0, "MiB": 1024.0**2, "GiB": 1024.0**3, "msec": 1.0}
# projected bytes of DRAM traffic per output byte (#3661 c1, at 9a5bb2f5): fresh, reuse
PROJECTED = {7: (1.86, 0.07), 10: (3.36, 0.89)}


def perf(path: Path) -> dict:
    out = {}
    if not path.exists():
        return out
    for line in path.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        f = line.split(",")
        if len(f) < 3 or f[0].startswith("<"):
            continue
        try:
            v = float(f[0])
        except ValueError:
            continue
        out[f[2]] = v * UNIT.get(f[1], 1.0)
    return out


def main() -> None:
    run = Path(sys.argv[1])
    cells = run / "cells"
    names = sorted(p.name for p in cells.glob("*.jsonl"))
    if not names:
        print("OUTCOME VOID: no cells")
        return
    calls = max(int(re.search(r"-c(\d+)\.jsonl$", n).group(1)) for n in names)
    rows = defaultdict(dict)  # (build, arm, t) -> rep -> measures
    bad = []
    for n in names:
        m = re.match(r"(\w+)-([\w-]+)-t(\d+)-r(\d+)-c(\d+)\.jsonl$", n)
        b, a, t, r, c = m.group(1), m.group(2), int(m.group(3)), int(m.group(4)), int(m.group(5))
        if c != calls:
            continue
        js = [json.loads(x) for x in (cells / n).read_text().splitlines() if x.strip()]
        if len(js) != calls or not all(j["ok"] for j in js):
            bad.append(n)
            continue
        rep = js[1:]
        med = lambda k: statistics.median(k(j) for j in rep)
        d = {
            "wall": med(lambda j: j["wall_ms"]),
            "dwall": med(lambda j: j["wall_ms"] - j["scan_ms"]),
            "cpu": med(lambda j: j["user_ms"] + j["sys_ms"]),
            "sys": med(lambda j: j["sys_ms"]),
            "flt": med(lambda j: j["minflt"]),
            "bytes": rep[0]["bytes"],
        }
        stem = n[: -len(f"-c{calls}.jsonl")]
        p6, p1 = perf(cells / f"{stem}-c{calls}.perf"), perf(cells / f"{stem}-c1.perf")
        i6, i1 = perf(cells / f"{stem}-c{calls}.imc"), perf(cells / f"{stem}-c1.imc")
        for k in ("llc_miss", "llc_ref", "load_l3_miss", "instructions", "cycles"):
            if k in p6 and k in p1:
                d[k] = (p6[k] - p1[k]) / (calls - 1)
        imc = [k for k in i6 if "data_" in k]
        if imc and all(k in i1 for k in imc):
            d["imc"] = sum(i6[k] - i1[k] for k in imc) / (calls - 1)
        rows[(b, a, t)][r] = d
    if bad:
        print(f"OUTCOME VOID: failed or incomplete cells {bad}")
        return

    def cell(b, a, t, k):
        v = [d[k] for d in rows.get((b, a, t), {}).values() if k in d]
        return statistics.median(v) if v else float("nan")

    def ratio(b, a1, a2, t, k="dwall"):
        r1, r2 = rows.get((b, a1, t), {}), rows.get((b, a2, t), {})
        v = [r1[r][k] / r2[r][k] for r in r1 if r in r2 and k in r1[r] and k in r2[r]]
        return statistics.median(v) if v else float("nan")

    print("build  arm         T  wall_ms  dwall_ms  GB/s(dwall)  cpu_ms  sys_ms  faults  Ir/B   LLCmiss/KB  IMC B/B")
    for b in BUILDS:
        for a in ARMS:
            for t in THREADS:
                by = cell(b, a, t, "bytes")
                g = lambda k: cell(b, a, t, k)
                print(
                    f"{b:6} {a:11} {t:2} {g('wall'):8.1f} {g('dwall'):9.1f} {by / g('dwall') / 1e6:11.2f}"
                    f" {g('cpu'):7.1f} {g('sys'):7.1f} {g('flt'):7.0f} {g('instructions') / by:6.2f}"
                    f" {g('llc_miss') / by * 1024:11.2f} {g('imc') / by:8.3f}"
                )
    print()
    print("scaling efficiency (throughput at T / (T x throughput at 1), decode wall)")
    for b in BUILDS:
        for a in ARMS:
            one = cell(b, a, 1, "bytes") / cell(b, a, 1, "dwall")
            eff = [cell(b, a, t, "bytes") / cell(b, a, t, "dwall") / (t * one) for t in THREADS]
            print(f"{b:6} {a:11} " + " ".join(f"T{t}:{e:.3f}" for t, e in zip(THREADS, eff)))
    print()
    print("paired ratios (median over reps), decode wall")
    for b in BUILDS:
        for t in THREADS:
            print(
                f"{b:6} T{t:<2} arena/fresh-keep {ratio(b, 'arena', 'fresh-keep', t):.4f}"
                f"  arena/fresh {ratio(b, 'arena', 'fresh', t):.4f}"
                f"  arena4/arena {ratio(b, 'arena4', 'arena', t):.4f}"
                f"  into-reuse/par {ratio(b, 'into-reuse', 'par', t, 'wall'):.4f}"
                f"  into-reuse/into-fresh {ratio(b, 'into-reuse', 'into-fresh', t, 'wall'):.4f}"
                f"  arena/par(wall) {ratio(b, 'arena', 'par', t, 'wall'):.4f}"
            )
    print()
    print("memory-controller bytes per output byte against #3661 c1's projection (fresh, reuse)")
    for b in BUILDS:
        for t, (pf, pr) in PROJECTED.items():
            mf = cell(b, "fresh-keep", t, "imc") / cell(b, "fresh-keep", t, "bytes")
            ma = cell(b, "arena", t, "imc") / cell(b, "arena", t, "bytes")
            print(f"{b:6} T{t:<2} fresh-keep {mf:.3f} (projected {pf})  arena {ma:.3f} (projected {pr})")
    print()
    hit = {(b, t): ratio(b, "arena", "fresh-keep", t) for b in BUILDS for t in (7, 10)}
    keep = all(v <= FLOOR for v in hit.values())
    summary = ", ".join(f"{b} T{t} {v:.4f}" for (b, t), v in hit.items())
    print(f"OUTCOME {'KEEP' if keep else 'KILL'}: arena/fresh-keep decode wall (rule <= {FLOOR} at 7 and 10 in both builds): {summary}")


if __name__ == "__main__":
    main()
