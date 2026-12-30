#!/usr/bin/env python3
"""Verify machine-code parity across paired builds of one layout.

  machine_code.py STOCK_EXE Z_EXE

Confirms from `objdump -d -C` that:
1. Both arms contain every shared hot function of the direct route with 256-bit
   AVX2 instructions wherever the 0.5.40 baseline has them.
2. The Z arm contains the expected joined front-end hot functions (`joined::dense`,
   `joined::fast`, `joined::head`, `joined::lanes`, `joined::fused`) with AVX2
   instructions in `dense`, `fast`, and `head`.
"""

import re
import subprocess
import sys

SHARED_HOT = (
    "spell_inline_long_avx2",
    "ranks::front",
    "wire_fwd_edges",
    "run_out_u16_const_bits",
    "edited_length",
)

Z_HOT = (
    ("joined::dense", True),
    ("joined::fast", True),
    ("joined::head", True),
    ("joined::lanes", False),
    ("joined::fused", False),
)


def census(exe, names):
    out = {h: [0, 0] for h in names}
    p = subprocess.Popen(
        ["objdump", "-d", "-C", "--no-show-raw-insn", exe],
        stdout=subprocess.PIPE,
        text=True,
    )
    cur = []
    for line in p.stdout:
        m = re.match(r"^[0-9a-f]+ <(.*)>:$", line)
        if m:
            cur = [h for h in names if h in m[1]]
        elif cur and line.startswith(" "):
            for h in cur:
                out[h][0] += 1
                out[h][1] += "%ymm" in line
    if p.wait():
        sys.exit(f"objdump failed on {exe}")
    return out


def check_pair(stock_exe, z_exe):
    base = census(stock_exe, SHARED_HOT)
    cand = census(z_exe, SHARED_HOT)
    bad = [
        h
        for h in SHARED_HOT
        if not base[h][0] or not cand[h][0] or bool(cand[h][1]) != bool(base[h][1])
    ]
    z_only = census(z_exe, [name for name, _ in Z_HOT])
    z_bad = [
        name
        for name, need_ymm in Z_HOT
        if not z_only[name][0] or (need_ymm and not z_only[name][1])
    ]
    for h in SHARED_HOT:
        print(
            f"{h}: stock={base[h][0]} insns ({base[h][1]} 256-bit); "
            f"z={cand[h][0]} insns ({cand[h][1]} 256-bit)"
        )
    for name, _ in Z_HOT:
        print(f"{name}: z={z_only[name][0]} insns ({z_only[name][1]} 256-bit)")
    if bad or z_bad:
        sys.exit(f"machine code parity FAILED: shared={bad} z={z_bad}")
    print("machine code: parity verified (shared AVX2 + joined front-end hot loops present)")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: machine_code.py STOCK_EXE Z_EXE")
    check_pair(sys.argv[1], sys.argv[2])
