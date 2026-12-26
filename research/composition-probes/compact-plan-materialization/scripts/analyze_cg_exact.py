#!/usr/bin/env python3
"""Exact per-function Callgrind bucket parser using `callgrind_annotate --auto=no`."""
import re
import subprocess
import sys
from collections import defaultdict

KEYS = [
    "chase",
    "spell_avx2",
    "spell_scalar",
    "capture",
    "emit",
    "ranks_front",
    "elim",
    "ind",
    "wire",
    "memset",
    "bench_main",
    "other",
]


def parse_callgrind(path: str):
    out = subprocess.check_output(
        ["callgrind_annotate", "--auto=no", "--inclusive=no", "--threshold=100", path],
        text=True,
    )
    buckets = defaultdict(lambda: [0, 0, 0])
    total = [0, 0, 0]
    in_table = False
    for line in out.splitlines():
        if "file:function" in line:
            in_table = True
            continue
        if not in_table:
            if "PROGRAM TOTALS" in line:
                m = re.match(
                    r"\s*([\d,]+)\s+\([^)]*\)\s+([\d,.]+)\s+\([^)]*\)\s+([\d,.]+)\s+",
                    line,
                )
                if m:
                    total = [
                        int(m.group(1).replace(",", "")),
                        int(m.group(2).replace(",", "")),
                        int(m.group(3).replace(",", "")),
                    ]
            continue
        m = re.match(
            r"\s*([\d,]+)\s+\([^)]*\)\s+([\d,.]+)\s+(?:\([^)]*\)\s+)?([\d,.]+)\s+",
            line,
        )
        if not m:
            continue
        ir = int(m.group(1).replace(",", ""))
        bc = 0 if m.group(2) == "." else int(m.group(2).replace(",", ""))
        bcm = 0 if m.group(3) == "." else int(m.group(3).replace(",", ""))
        if "spell_tag128_d2_avx2" in line or "spell_inline_long_avx2" in line:
            k = "spell_avx2"
        elif "spell_tag128_d2_scalar" in line or "spell_inline_long_portable" in line:
            k = "spell_scalar"
        elif "run_out_tag128_const_bits" in line or "run_out_u16_const_bits" in line:
            k = "chase"
        elif "Program>::capture" in line:
            k = "capture"
        elif "Program>::emit" in line:
            k = "emit"
        elif "ranks::front" in line:
            k = "ranks_front"
        elif "eliminate_narrow_bm8_avx2" in line or "put_cold_bm8" in line:
            k = "elim"
        elif "induced_out_scratch_flat" in line:
            k = "ind"
        elif "wire_fwd_edges_aa" in line or "wire_fwd_slow" in line:
            k = "wire"
        elif "bench_mat::main" in line:
            k = "bench_main"
        elif "__memset" in line:
            k = "memset"
        else:
            k = "other"
        buckets[k][0] += ir
        buckets[k][1] += bc
        buckets[k][2] += bcm
    return total, buckets


def main():
    paths = sys.argv[1:]
    base = None
    for p in paths:
        total, b = parse_callgrind(p)
        ex_ir = total[0] - b["bench_main"][0]
        if base is None:
            base = (total, b, ex_ir)
            d_str = ""
        else:
            d_str = (
                f" | vs base: dIr={(total[0]-base[0][0])/1e6:+.2f}M"
                f" ({100*(ex_ir-base[2])/base[2]:+.2f}% ex-main),"
                f" dBcm={(total[2]-base[0][2])/1e6:+.2f}M"
            )
        name = p.split("/")[-1]
        print(
            f"=== {name} === TOTAL: {total[0]/1e6:.2f}M Ir, "
            f"{total[1]/1e6:.2f}M Bc, {total[2]/1e6:.2f}M Bcm | "
            f"ex-main: {ex_ir/1e6:.2f}M Ir{d_str}"
        )
        for k in KEYS:
            if b[k][0]:
                print(
                    f"  {k:12s}: {b[k][0]/1e6:7.2f}M Ir  "
                    f"{b[k][1]/1e6:7.2f}M Bc  {b[k][2]/1e6:6.2f}M Bcm"
                )


if __name__ == "__main__":
    main()
