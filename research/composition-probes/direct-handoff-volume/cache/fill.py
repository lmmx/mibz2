#!/usr/bin/env python3
"""Test the scratch recurrence against the completed outer observations."""

from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
import re
import subprocess as sp
import sys

from collect import P, ROLES, folder, inputs, local
from consumer import FIELDS, RECORD
from reconcile import graph

LIB = Path("/usr/lib/x86_64-linux-gnu/libc.so.6")
LIBHASH = "9792e3cbb541c8f44c7acf5f14f4022ea62998ecc787d326bed4d8b6547dfd92"
TARGET = "0x0000000000163280"
COSTS = ["calls", "Dw", "D1mw", "DLmw", "DLdmw", "Ir", "Bc"]


def code(root):
    """Check the bulk-fill relocation and the recorded libc implementation."""
    assert inputs.digest(LIB) == LIBHASH
    obj = ["objdump", "-Cd", "--no-show-raw-insn"]
    asm = sp.check_output(
        [*obj, "--start-address=" + TARGET, "--stop-address=0x16335c", LIB], text=True
    )
    assert re.search(r"\b163353:\s+rep stos %al,%es:\(%rdi\)", asm)
    print("libc", LIB, LIBHASH, "entry", TARGET, "rep_stosb", "0x163353")
    for layout, arm in product(local.LAYOUTS, local.ARMS):
        exe = local.driver(root, "prof", arm, layout)
        ident = inputs.digest(exe)
        manifest = (P / f"results-S/assembly-profile-{layout}.txt").read_text().splitlines()
        assert manifest[manifest.index(arm + " profile") + 1].split()[2] == ident
        text = sp.check_output([*obj, exe], text=True)
        (f,) = [
            chunk for chunk in text.split("\n\n") if chunk.split("\n")[0].endswith(RECORD + ">:")
        ]
        (fill,) = [s for s in f.splitlines() if "<memset@" in s]
        assert "call" in fill
        print("binary", layout, arm, ident, "fill", fill.split()[0].rstrip(":"))


def edge(dest):
    """Identify the concrete libc edge by symbol, object and source span."""
    lines = (dest / "ir").read_text().splitlines()

    def unique(reg):
        (v,) = [m[1] for s in lines if (m := re.match(reg, s))]
        return v

    libc = unique(r"c?ob=\((\d+)\) " + re.escape(str(LIB)) + r"$")
    source = unique(r"(?:fl|fi|cfi|cfl|fe)=\((\d+)\) .*/library/core/src/ptr/mod.rs$")
    caller = unique(r"c?fn=\((\d+)\) .*" + re.escape(RECORD) + r"$")
    dest_id = unique(r"c?fn=\((\d+)\) " + TARGET + r"$")
    seen = []
    for i, s in enumerate(lines):
        if m := re.match(r"fn=\((\d+)\)", s):
            current = m[1]
        if s.split()[:1] == [f"cfn=({dest_id})"] and current == caller:
            assert lines[i - 2].split()[0] == f"cob=({libc})"
            assert lines[i - 3].split()[0] == "1963" and lines[i - 4].split()[0] == f"fi=({source})"
            seen.append(i)
    assert len(seen) == 1
    arcs = defaultdict(Counter)
    graph(lines, FIELDS + (TARGET,), arcs)
    return arcs[RECORD, TARGET]


def report(root):
    """Always read both control and S for both cache models."""
    prior = (P / "volume/regrow.txt").read_text().splitlines()
    verdict = Counter()
    print("file growths filled", *COSTS, "Dw_over_bytes calls_exact writes_within_5pct")
    for cell in ROLES:
        p = folder(root, *cell, scope="consumer")
        item = cell[1]
        (r,) = [line.split() for line in prior if line.startswith(f"growth {item} ")]
        n, m = map(int, r[5:7])
        assert int(r[10]) == 0
        stats = edge(p)
        exact = stats["calls"] == n
        ok = abs(stats["Dw"] - m) <= m * 0.05
        verdict["calls", exact] += 1
        verdict["writes", ok] += 1
        print(p.name, n, m, *(stats[k] for k in COSTS), f"{stats['Dw'] / m:.8f}", exact, ok)
    for (test, result), count in sorted(verdict.items()):
        print("decision", test, "met" if result else "miss", count)


if __name__ == "__main__":
    assert __debug__ and sys.argv[2:] in ([], ["--code"])
    (code if "--code" in sys.argv else report)(Path(sys.argv[1]))
