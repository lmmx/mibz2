#!/usr/bin/env python3
"""Every build of one layout has the hot functions, with 256-bit code wherever the base has it.

  machine_code.py BASE_EXE EXE...

For each hot function of the direct route: its instructions, and those that use a 256-bit register, in
each binary. It fails if a function is absent from any, or if one lacks the 256-bit code the base has.
Presence only: it says nothing of how much of a function is 256-bit, or which part. The frame pool
compiles some of them twice, for frames and for a plain buffer, so sizes are shown and not compared.
"""

import re
import subprocess
import sys

HOT = (
    "spell_inline_long_avx2",
    "ranks::front",
    "wire_fwd_edges",
    "run_out_u16_const_bits",
    "edited_length",
)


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


got = [census(x) for x in sys.argv[1:]]
bad = [h for h in HOT if any(not c[h][0] or bool(c[h][1]) != bool(got[0][h][1]) for c in got)]
for h in HOT:
    print(f"{h}: " + "; ".join(f"{c[h][0]} instructions, {c[h][1]} of them 256-bit" for c in got))
print(
    f"machine code: DIFFERS in {', '.join(bad)}"
    if bad
    else "machine code: every hot function present, with 256-bit code wherever the base has it"
)
sys.exit(bool(bad))
