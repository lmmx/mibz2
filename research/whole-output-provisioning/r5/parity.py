#!/usr/bin/env python3
"""parity.py BASE PROTO...: are the decoder's functions compiled alike in both builds?

Disassembles each and compares, function by function, the instruction names in order. Fails if a
function of `mibz2` in both uses a wider or narrower vector register in one: a lost target feature.
"""

import re
import subprocess
import sys
from collections import defaultdict


def functions(exe: str) -> dict:
    said = subprocess.run(
        ["objdump", "-d", "-C", "--no-show-raw-insn", exe],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    out: dict = defaultdict(list)
    name = None
    for line in said.splitlines():
        if m := re.match(r"^[0-9a-f]+ <(.*)>:$", line):
            name = re.sub(r"::h[0-9a-f]{16}$", "", m[1])
            if "mibz2" not in name:
                name = None
            else:
                out[name].append(([], set()))
        elif name and (m := re.match(r"^\s+[0-9a-f]+:\s+(\S+)(.*)$", line)):
            ops, wide = out[name][-1]
            ops.append(m[1])
            wide.update(re.findall(r"%([xyz]mm)", m[2]))
    return {k: sorted((tuple(o), max(w, default="")) for o, w in v) for k, v in out.items()}


def main() -> None:
    base, bad = functions(sys.argv[1]), False
    for exe in sys.argv[2:]:
        other = functions(exe)
        both = base.keys() & other.keys()
        same = {k for k in both if base[k] == other[k]}
        print(
            f"{exe.rsplit('/', 1)[-1]}: {len(both)} functions in both, {len(same)} the same instructions in order"
        )
        for k in sorted(both - same):
            print(
                f"  differs: {k}: {sum(len(o) for o, _ in base[k])}, {sum(len(o) for o, _ in other[k])} instructions"
            )
            if {w for _, w in base[k]} != {w for _, w in other[k]}:
                bad = True
                print("    NOT THE SAME VECTOR WIDTH")
        print(f"  only in one: {len(base.keys() ^ other.keys())}")
        for k in sorted(base.keys() - other.keys()):
            print(f"    base: {k}")
        for k in sorted(other.keys() - base.keys()):
            print(f"    prototype: {k}")
    sys.exit(bad)


if __name__ == "__main__":
    main()
