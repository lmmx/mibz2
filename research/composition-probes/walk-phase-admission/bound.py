#!/usr/bin/env python3
"""Upper bound on walk-phase admission (b1) from a bench-distillate-i9 bundle.

Usage: python3 -I bound.py RUN_DIR [X4_CORE_MS]

RUN_DIR is an extracted distillate-i9 run (m2/, m3/). X4_CORE_MS is qbase's in-API core-ms
on Wikidata x4 at ten threads (default 1513.0, x4-core-ms-ledger, #3604 samples).
Reads only; prints the bound. Standard library only.
"""
import statistics
import sys
from pathlib import Path


def walk(path):
    rows = []
    for line in path.read_text().splitlines()[1:]:
        f = line.split("\t")
        ns = [int(x) for x in f[2:]]
        rows.append((min(ns), statistics.median(ns)))
    return rows


def probe(path):
    out = {}
    for line in path.read_text().splitlines():
        if line.startswith("#") or line.startswith("bytes") or "\t" not in line:
            continue
        f = line.split("\t")
        out[int(f[0])] = (float(f[2]), float(f[4]))  # ns_median, cycles_median
    return out


def main():
    run = Path(sys.argv[1])
    x4 = float(sys.argv[2]) if len(sys.argv) > 2 else 1513.0
    print("build\tstat\tblocks\twalk_core_ms_w1\twalk_core_ms_w10\texcess_core_ms_x1"
          "\texcess_core_ms_x4\tshare_of_x4_in_api\twall_ms_at_1_over_9.8")
    for build in ("default", "jcc32"):
        w1, w10 = walk(run / f"m3/{build}-w1.tsv"), walk(run / f"m3/{build}-w10.tsv")
        assert len(w1) == len(w10)
        for i, stat in enumerate(("min", "median")):
            a = sum(r[i] for r in w1) / 1e6
            b = sum(r[i] for r in w10) / 1e6
            ex4 = 4 * (b - a)
            print(f"{build}\t{stat}\t{len(w1)}\t{a:.1f}\t{b:.1f}\t{b - a:.1f}\t{ex4:.1f}"
                  f"\t{ex4 / x4:.3%}\t{ex4 / 9.8:.1f}")
    print()
    print("build\tk_busy\tratio_2MiB_ns\tratio_4MiB_ns\tratio_4MiB_cycles\tratio_64MiB_ns")
    for build in ("default", "jcc32"):
        base = probe(run / f"m2/{build}-k1-probe.tsv")
        for k in (2, 4, 6, 8, 10):
            p = probe(run / f"m2/{build}-k{k}-probe.tsv")
            print(f"{build}\t{k}\t{p[2097152][0] / base[2097152][0]:.2f}"
                  f"\t{p[4194304][0] / base[4194304][0]:.2f}"
                  f"\t{p[4194304][1] / base[4194304][1]:.2f}"
                  f"\t{p[67108864][0] / base[67108864][0]:.2f}")


if __name__ == "__main__":
    main()
