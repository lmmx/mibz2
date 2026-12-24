#!/usr/bin/env python3
"""ind_cgbranch.py (INV1 induction): per-branch simulated mispredicts (callgrind Bcm) of the shipped
BM8 elimination kernel, src/open/endpoint/out_scratch_flat.rs at pin 10ffe9de12b6, on the three
calibration blocks (/home/user/scratch/pic/calib/cg-b{1,51,379}.out). Screening ratios only.

    python3 ind_cgbranch.py
"""
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ind_cgsplit import CAL, BLOCKS, parse  # noqa: E402

LINES = {2077: "loop (left/failed)", 2079: "range guard", 2084: "x == y", 2093: "wx == 0",
         2095: "wy == 0", 2101: "inline guard (m,n<=32, end<=limit)", 2115: "aw < bw", 2132: "aw > bw"}


def main():
    for b, c in BLOCKS.items():
        acc = parse(b)
        st = c["steps"]
        tot = sum(v[2] for (f, l), v in acc.items() if f == "out_scratch_flat.rs" and 2060 <= l <= 2187)
        kind = empty = 0
        print(f"x1-{b}: steps {st}; kernel lines 2060-2187 Bcm {tot} ({tot / st:.3f}/step)")
        for ln, name in LINES.items():
            v = acc.get(("out_scratch_flat.rs", ln), [0, 0, 0])
            print(f"   {ln} {name:38s} Bc {v[1]:6d} ({v[1] / st:.3f}/step)  Bcm {v[2]:6d} ({v[2] / st:.3f}/step)")
            if ln in (2115, 2132):
                kind += v[2]
            if ln in (2093, 2095):
                empty += v[2]
        print(f"   removed by PES-W (kind + empty): {kind + empty} = {(kind + empty) / st:.3f}/step "
              f"(kind {kind / st:.3f}, empty {empty / st:.3f})")


if __name__ == "__main__":
    main()
