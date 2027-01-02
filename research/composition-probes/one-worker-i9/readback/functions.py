"""Compare 0.5.42 with the candidate function by function, in each code layout.

`functions.py BUILDS` reads BUILDS/{stock,cand}-{D,J}/ab. Padding, comments and the addresses of
direct jumps, calls and RIP-relative operands are ignored. It prints the functions whose instruction
count or sequence of operations differs, and how many others match.
"""

import re
import subprocess
import sys

JUMP = re.compile(r"\b(j\w+|call)\s+[0-9a-f]+ <.*")
PAD = re.compile(r"(nop|data16|cs nopw|xchg +%ax,%ax)")


def functions(path):
    text = subprocess.run(
        ["objdump", "-d", "--no-show-raw-insn", "-C", path], capture_output=True, text=True, check=True
    ).stdout
    found, body = {}, None
    for line in text.splitlines():
        if head := re.match(r"^[0-9a-f]+ <(.*)>:$", line):
            body = found.setdefault(re.sub(r"::h[0-9a-f]{16}", "", head[1]), [])
        elif (code := re.match(r"^\s*[0-9a-f]+:\t(.*)$", line)) and body is not None:
            op = code[1].split("#")[0].strip()
            if not PAD.match(op):
                body.append(re.sub(r"-?0x[0-9a-f]+\(%rip\)", "RIP", JUMP.sub(r"\1", op)))
    return found


print("layout\tfunction\tinstructions in 0.5.42\tin the candidate")
for layout in "DJ":
    stock, cand = (functions(f"{sys.argv[1]}/{arm}-{layout}/ab") for arm in ("stock", "cand"))
    same = 0
    for name in sorted(stock.keys() | cand.keys()):
        a, b = stock.get(name), cand.get(name)
        if a == b:
            same += 1
        else:
            print(layout, name, *("none" if x is None else len(x) for x in (a, b)), sep="\t")
    print(f"{layout}\t({same} other functions match)\t\t")
