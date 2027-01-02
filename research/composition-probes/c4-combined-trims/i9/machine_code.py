"""Check that a stock and a combined build of one layout differ as registered.

`machine_code.py STOCK TRIMS`. Both hold every hot function of the direct route, with 256-bit AVX2
instructions wherever stock has them. The combined chase is longer, for its second loop.
"""

import re
import subprocess
import sys

CHASE = "run_out_u16_const_bits"
SHARED = (
    "spell_inline_long_avx2",
    "wire_fwd_edges",
    "wire_fwd_slow",
    CHASE,
    "edited_length",
    "try_direct_crc",
    "spell_direct_crc",
    "joined::dense",
    "joined::fused",
)


def census(exe):
    """{name: [instructions, those on 256-bit registers]} over the functions each name is in"""
    out = {h: [0, 0] for h in SHARED}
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


def check_pair(stock_exe, trims_exe):
    stock, trims = census(stock_exe), census(trims_exe)
    for h in SHARED:
        print(f"{h}: stock {stock[h]}, trims {trims[h]} (instructions, 256-bit)")
    bad = [
        h
        for h in SHARED
        if not stock[h][0] or not trims[h][0] or bool(stock[h][1]) != bool(trims[h][1])
    ]
    if trims[CHASE][0] <= stock[CHASE][0]:
        bad.append(CHASE)
    if bad:
        sys.exit(f"machine_code.py: not the registered pair: {bad}")


if __name__ == "__main__":
    check_pair(*sys.argv[1:3])
