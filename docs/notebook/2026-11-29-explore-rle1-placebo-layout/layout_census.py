"""Per-function code-layout census of two or more release `ab` builds.

Usage: python3 layout_census.py REF OTHER [OTHER ...]
Each argument is a path to an `examples/ab` binary built with `cargo build --release --example ab`.
For every `mibz2` text symbol present once and at the same size in REF and OTHER, it counts how
many start at the same address modulo 64 (cache line / op-cache window) and modulo 4096 (page).
Equal size and equal start mod 64 means the function's internal 64-byte alignment is the same.
"""

import re
import subprocess
import sys


def syms(path):
    """Map each demangled text symbol (hash suffix dropped) to its (address, size) entries."""
    out = subprocess.run(
        ["nm", "-C", "--defined-only", "-S", path], capture_output=True, text=True, check=True
    ).stdout
    d = {}
    for line in out.splitlines():
        parts = line.split(" ", 3)
        if len(parts) < 4 or parts[2] not in "tT":
            continue
        name = re.sub(r"::h[0-9a-f]{16}$", "", parts[3])
        d.setdefault(name, []).append((int(parts[0], 16), int(parts[1], 16)))
    return d


ref = syms(sys.argv[1])
for other_path in sys.argv[2:]:
    other = syms(other_path)
    resized = sorted(
        n
        for n, v in ref.items()
        if "mibz2" in n and n in other and [s for _, s in v] != [s for _, s in other[n]]
    )
    for m in (64, 4096):
        same = tot = 0
        for n, v in ref.items():
            o = other.get(n)
            if "mibz2" not in n or len(v) != 1 or not o or len(o) != 1 or o[0][1] != v[0][1]:
                continue
            tot += 1
            same += o[0][0] % m == v[0][0] % m
        print(f"{other_path}: same start mod {m}: {same}/{tot}")
    print(f"{other_path}: resized mibz2 functions: {resized}")
