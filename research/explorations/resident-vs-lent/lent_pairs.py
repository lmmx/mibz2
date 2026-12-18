#!/usr/bin/env python3
"""Resident against lent, from an unchanged bench-worker-resident-decode-i9 bundle.

Reads the bundle's cells/*.jsonl exactly as the frozen scorer does
(research/explorations/worker-resident-decode/i9/score.py at 4e8c3977: repeat calls 1..CALLS-1
of the CALLS-call process, medians per rep; ratios paired within a rep, then the median over
reps) and prints what that scorer lists as "reported, deciding nothing" but does not print:
each resident arm against `lent`, per rep and as the median, at every worker count, plus
CPU, system time and minor faults at 10 workers. It also evaluates, for information only, the
counterfactual second rule this review would have frozen before the run (resident / lent at
10 workers at most 0.915 in both builds for `hash` and `nl`). The run's frozen verdict is not
changed or re-scored here.

Usage: python3 -I lent_pairs.py BUNDLE_DIR
"""

import json
import re
import statistics
import sys
from pathlib import Path

ARMS = ["resw2", "resw4", "resw0", "resofw2"]
CONSUMERS = ["none", "hash", "nl", "tok"]
BUILDS = ["default", "jcc32"]
THREADS = [1, 4, 7, 10]
FLOOR = 0.915


def main() -> None:
    """Print the resident arms against lent from the bundle directory in argv[1]."""
    cells = Path(sys.argv[1]) / "cells"
    names = sorted(p.name for p in cells.glob("*.jsonl"))
    calls = max(int(re.search(r"-c(\d+)\.jsonl$", n).group(1)) for n in names)
    rows: dict = {}
    for n in names:
        m = re.match(r"(\w+)-(\w+)-(\w+)-t(\d+)-r(\d+)-c(\d+)\.jsonl$", n)
        b, a, c, t, r, k = (
            m.group(1),
            m.group(2),
            m.group(3),
            int(m.group(4)),
            int(m.group(5)),
            int(m.group(6)),
        )
        if k != calls:
            continue
        js = [json.loads(x) for x in (cells / n).read_text().splitlines() if x.strip()]
        assert len(js) == k and all(j["ok"] for j in js), n
        rep = js[1:]
        med = lambda f: statistics.median(f(j) for j in rep)
        rows.setdefault((b, a, c, t), {})[r] = {
            "wall": med(lambda j: j["wall_ms"]),
            "cpu": med(lambda j: j["user_ms"] + j["sys_ms"]),
            "sys": med(lambda j: j["sys_ms"]),
            "flt": med(lambda j: j["minflt"]),
        }

    def pairs(b, a1, a2, c, t, k="wall"):
        r1, r2 = rows[(b, a1, c, t)], rows[(b, a2, c, t)]
        return [r1[r][k] / r2[r][k] for r in sorted(r1) if r in r2]

    print(
        f"calls per process {calls}; ratios paired within a rep, median over reps (per-rep values in brackets)"
    )
    print()
    print("wall, resident arm / lent")
    for b in BUILDS:
        for c in CONSUMERS:
            for t in THREADS:
                parts = []
                for a in ARMS:
                    v = pairs(b, a, "lent", c, t)
                    parts.append(
                        f"{a}/lent {statistics.median(v):.4f} [{' '.join(f'{x:.3f}' for x in v)}]"
                    )
                print(f"{b:7} {c:4} T{t:<2} " + "  ".join(parts))
    print()
    print("10 workers, res:2 / lent: cpu, sys and minor-fault ratios (median over reps)")
    for b in BUILDS:
        for c in CONSUMERS:
            print(
                f"{b:7} {c:4} "
                + "  ".join(
                    f"{k} {statistics.median(pairs(b, 'resw2', 'lent', c, 10, k)):.3f}"
                    for k in ("cpu", "sys", "flt")
                )
            )
    print()
    print(
        f"counterfactual second rule (information only; not frozen before the run): res:2 / lent wall at 10 workers <= {FLOOR} in both builds"
    )
    for c in ("hash", "nl"):
        v = {b: statistics.median(pairs(b, "resw2", "lent", c, 10)) for b in BUILDS}
        ok = all(x <= FLOOR for x in v.values())
        print(
            f"  {c}: {', '.join(f'{b} {x:.4f}' for b, x in v.items())} -> {'would beat lent' if ok else 'no gain over the shipped lent API'}"
        )


if __name__ == "__main__":
    main()
