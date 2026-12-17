#!/usr/bin/env python3
"""Count jumps (and cmp/test+jcc fused pairs) whose bytes cross or end on a 32-byte boundary,
in functions whose demangled name matches a pattern.  usage: jcc_cross.py BIN PATTERN"""
import re, subprocess, sys
binp, pat = sys.argv[1], sys.argv[2]
dis = subprocess.run(["objdump", "-d", "-C", "--no-show-raw-insn", binp], capture_output=True, text=True).stdout
# need lengths: use raw insn version
dis = subprocess.run(["objdump", "-d", "-C", binp], capture_output=True, text=True).stdout
fn = None; insns = []; out = {}
for line in dis.splitlines():
    m = re.match(r"^([0-9a-f]+) <(.*)>:$", line)
    if m:
        fn = m.group(2) if re.search(pat, m.group(2)) else None
        if fn: out[fn] = []
        continue
    if fn is None: continue
    m = re.match(r"^\s+([0-9a-f]+):\t((?:[0-9a-f]{2} )+)\s*\t?(\S+)?\s*(.*)$", line)
    if not m: continue
    addr = int(m.group(1), 16); n = len(m.group(2).split()); mn = m.group(3) or ""
    out[fn].append((addr, n, mn, m.group(4)))
for f, ins in out.items():
    cross = []
    for i, (a, n, mn, ops) in enumerate(ins):
        if not mn.startswith("j"): continue
        start = a
        if i and ins[i-1][2] in ("cmp", "test", "and", "add", "sub", "inc", "dec") and mn != "jmp":
            start = ins[i-1][0]
        end = a + n  # exclusive
        if start // 32 != (end - 1) // 32 or end % 32 == 0:
            cross.append(f"{start:x}+{end-start}:{mn}")
    lo, hi = ins[0][0], ins[-1][0]
    print(f"{f[:90]} [{lo:x}-{hi:x}] {len(cross)} crossing: {' '.join(cross[:12])}")
