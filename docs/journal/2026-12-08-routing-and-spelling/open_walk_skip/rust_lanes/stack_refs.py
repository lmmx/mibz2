#!/usr/bin/env python3
"""Count explicit stack-relative data operands in Walk::run, across all live widths."""

from collections import Counter
import csv
from pathlib import Path
import re
import subprocess as sp
import sys

from pinned_screen import fold, widths, here


def counts(dest, k):
    binary = dest / f"build{k}/target/release/examples/tie_driver"
    asm = sp.check_output(["objdump", "-d", "-C", "--no-show-raw-insn", binary], text=True)
    ops = {int(x, 16): op for x, op in re.findall(r"^\s*([0-9a-f]+):\s+(.+)$", asm, re.M)}
    assert f"blocks 431 bytes 209700196 fold {fold}" in (dest / f"inst{k}.log").read_text()
    text = (dest / f"inst{k}.cg").read_text()
    assert "positions: instr line" in text and "events: Ir Dr Dw " in text
    all_self, reads, writes, ir_stack = Counter(), 0, 0, 0
    seen = set()
    for fn, addr, ir, dr, dw in iter_lines(text):
        all_self.update(Ir=ir, Dr=dr, Dw=dw)
        m = re.fullmatch(r"<mibz2::open::lanes::Walk>::run::<(\d+)>", fn)
        if m:
            seen.add(int(m[1]))
            # AT&T syntax. LEA has no data count. Exclude implicit push/pop/call
            # traffic and derived pointers even when they point into the stack.
            op = ops[addr]
            if "(%rsp" in op and not op.startswith(("push", "pop", "call")):
                if dr or dw:
                    ir_stack += ir
                reads += dr
                writes += dw
    assert seen == set(range(1, k + 1))
    totals = list(map(int, re.search(r"^totals: (.+)$", text, re.M)[1].split()))[:3]
    assert totals == [all_self[e] for e in ("Ir", "Dr", "Dw")]
    with (here / "pinned.csv").open() as f:
        row = next(r for r in csv.DictReader(f) if r["scope"] == "walk" and int(r["k"]) == k)
        print(
            k,
            *totals,
            ir_stack,
            totals[0] - ir_stack,
            reads,
            writes,
            reads + writes,
            totals[1] + totals[2] - reads - writes,
            sep=",",
        )
        if totals != [int(row[e]) for e in ("Ir", "Dr", "Dw")]:
            print("Instruction/reference counts differ from pinned.csv", file=sys.stderr)


def iter_lines(text):
    lines = iter(text.splitlines())
    fn = ""
    for line in lines:
        if line.startswith("fn="):
            fn = line[3:]
        elif line.startswith("calls="):
            assert next(lines).startswith("0x")  # inclusive cost, counted in callee
        elif line.startswith("0x"):
            addr, _, *cost = line.split()
            ir, dr, dw = (list(map(int, cost)) + [0, 0])[:3]
            yield fn, int(addr, 16), ir, dr, dw


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    print("k,Ir,Dr,Dw,rsp_mem_Ir,other_Ir,rsp_Dr,rsp_Dw,rsp_refs,other_refs")
    for k in widths:
        counts(Path(sys.argv[1]), k)
