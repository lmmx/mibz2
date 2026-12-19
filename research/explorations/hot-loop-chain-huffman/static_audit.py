"""Static spill audit per arm.

The compiled function holding the arm's inlined kernel (`drivers::<arm>::run`, or
`v7_run`/`v8_run`/`v9_run`): instructions, frame bytes, `rsp` references and calls.

usage: static_audit.py BINARY
"""

import re
import subprocess
import sys

dis = subprocess.run(
    ["objdump", "-d", "--no-show-raw-insn", "-M", "intel", "-C", sys.argv[1]],
    capture_output=True,
    text=True,
).stdout
print("arm\tfunction\tinsns\tframe_B\trsp_refs\tcalls")
for f in re.split(r"\n(?=[0-9a-f]+ <)", dis):
    m = re.match(r"[0-9a-f]+ <(hlc_huff_screen::(?:drivers::(\w+)::run|(v\d)_run))>:", f)
    if not m:
        continue
    arm = (m.group(2) or m.group(3)).upper()
    ins = [
        x.group(1).strip()
        for x in (re.match(r"\s+[0-9a-f]+:\t(.*)", l) for l in f.splitlines()[1:])
        if x
    ]
    frame = next((int(i.split(",")[1], 16) for i in ins if i.startswith("sub    rsp,")), 0)
    print(
        f"{arm}\t{m.group(1).split('::', 1)[1]}\t{len(ins)}\t{frame}\t{sum('rsp' in i for i in ins)}\t{sum(i.startswith('call') for i in ins)}"
    )
