#!/usr/bin/env python3
"""Check that a stock and a C4 build of one layout differ as registered: `machine_code.py STOCK C4`.

Both hold every shared hot function of the direct route, with 256-bit AVX2 instructions wherever
stock has them, and only C4 holds the direct-claim walk and speller.
"""

import re
import subprocess
import sys

SHARED = (
    "spell_inline_long_avx2",
    "wire_fwd_edges",
    "run_out_u16_const_bits",
    "edited_length",
    "joined::dense",
    "joined::fast",
    "joined::head",
    "joined::lanes",
    "joined::fused",
)
C4_ONLY = ("try_direct_crc", "spell_direct_crc")


def census(exe):
    """{name: [instructions, those on 256-bit registers]} over the functions each name is in"""
    out = {h: [0, 0] for h in SHARED + C4_ONLY}
    text = subprocess.run(
        ["objdump", "-d", "-C", "--no-show-raw-insn", exe],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    cur = []
    for line in text.splitlines():
        if m := re.match(r"^[0-9a-f]+ <(.*)>:$", line):
            cur = [h for h in out if h in m[1]]
        elif cur and line.startswith(" "):
            for h in cur:
                out[h][0] += 1
                out[h][1] += "%ymm" in line
    return out


def check_pair(stock_exe, c4_exe):
    stock, c4 = census(stock_exe), census(c4_exe)
    for h in SHARED + C4_ONLY:
        print(f"{h}: stock {stock[h]}, c4 {c4[h]} (instructions, 256-bit)")
    bad = [
        h for h in SHARED if not stock[h][0] or not c4[h][0] or bool(stock[h][1]) != bool(c4[h][1])
    ]
    bad += [h for h in C4_ONLY if stock[h][0] or not c4[h][0]]
    if bad:
        sys.exit(f"machine_code.py: not the registered pair: {bad}")


if __name__ == "__main__":
    check_pair(*sys.argv[1:3])
