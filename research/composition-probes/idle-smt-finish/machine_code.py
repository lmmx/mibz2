#!/usr/bin/env python3
"""Both arms carry the same hot loops, compiled for the same instruction set.

  machine_code.py BASE_EXE ARM_EXE

For each hot function of the direct route: the instruction count and the count that use a 256-bit
register, in each binary. It fails if a function is absent from either, or if one arm lacks the 256-bit
code the other has. No arm changes a kernel, so a large difference in size is also refused.
"""

import re
import subprocess
import sys

HOT = {
    "spell_inline_long_avx2": True,
    "ranks::front": True,
    "wire_fwd_edges": True,
    "run_out_u16_const_bits": False,
    "edited_length": False,
}


def census(exe):
    out = {h: [0, 0] for h in HOT}
    p = subprocess.Popen(
        ["objdump", "-d", "-C", "--no-show-raw-insn", exe], stdout=subprocess.PIPE, text=True
    )
    cur = []
    for line in p.stdout:
        m = re.match(r"^[0-9a-f]+ <(.*)>:$", line)
        if m:
            cur = [h for h in HOT if h in m[1]]
        elif cur and line.startswith(" "):
            for h in cur:
                out[h][0] += 1
                out[h][1] += "%ymm" in line
    if p.wait():
        sys.exit("objdump failed")
    return out


base, cand = census(sys.argv[1]), census(sys.argv[2])
bad = []
for h, wide in HOT.items():
    (n, y), (m, z) = base[h], cand[h]
    print(f"{h}: base {n} instructions, {y} of them 256-bit; arm {m}, {z}")
    if not n or not m or (wide and not (y and z)) or bool(y) != bool(z) or abs(m - n) > 0.1 * n:
        bad.append(h)
print(
    "machine code: "
    + (f"DIFFERS in {', '.join(bad)}" if bad else "same hot functions, same instruction set")
)
sys.exit(bool(bad))
