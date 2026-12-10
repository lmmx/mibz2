#!/usr/bin/env python3
"""Join Callgrind instruction addresses to explicit rsp memory operands in objdump."""

import collections
import gzip
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent


def positions(value, old):
    """Decode one compressed Callgrind position component."""
    if value == "*":
        return old
    if value[0] in "+-":
        return old + int(value, 0)
    return int(value, 0)


def measure(arm):
    """Sum self events and match explicit stack operands by object and address."""
    text = gzip.open(HERE / "results" / f"{arm}-induced-assembly.txt.gz", "rt").read()
    stack = {}
    for line in text.splitlines():
        m = re.match(r"^\s*([0-9a-f]+):\s+(?:[0-9a-f]{2} )+\s*([a-z].*)$", line)
        if m and "(%rsp" in m[2] and not m[2].startswith(("lea", "nop")):
            stack[int(m[1], 16)] = m[2]
    objs = {}
    obj = ""
    address = linepos = 0
    arc = False
    total = [0] * 9
    got = [0] * 9
    counts = collections.defaultdict(lambda: [0] * 9)
    source = HERE / "results" / f"{arm}-instr.callgrind"
    content = (
        source.read_text()
        if source.exists()
        else gzip.decompress(source.with_name(source.name + ".gz").read_bytes()).decode()
    )
    for line in content.splitlines():
        if line.startswith("summary: "):
            total = list(map(int, line.split()[1:]))
        m = re.match(r"(c?ob)=\((\d+)\)(?: (.*))?$", line)
        if m:
            kind, i, name = m.groups()
            if name is not None:
                objs[i] = name
            if kind == "ob":
                obj = objs[i]
        if line.startswith("calls="):
            arc = True
            continue
        if not re.match(r"^(0x[0-9a-f]|[*+\-\d])", line):
            continue
        fields = line.split()
        address = positions(fields[0], address)
        linepos = positions(fields[1], linepos)
        if arc:
            arc = False
            continue
        values = list(map(int, fields[2:])) + [0] * 9
        for i in range(9):
            got[i] += values[i]
        if obj.endswith("/endpoint_direct_tie") and address in stack:
            for i in range(9):
                counts[address][i] += values[i]
    assert got == total, (got, total)
    rows = [
        {"address": hex(a), "instruction": stack[a], "events": v} for a, v in sorted(counts.items())
    ]
    return {
        "totals": total,
        "explicit_rsp_events": [sum(v[i] for v in counts.values()) for i in range(9)],
        "executed_rsp_sites": len(counts),
        "rows": rows,
    }


if __name__ == "__main__":
    result = {arm: measure(arm) for arm in ("base", "minimal", "mirrored", "hoisted")}
    (HERE / "results/traffic-summary.json").write_text(json.dumps(result, indent=2) + "\n")
    print(
        json.dumps(
            {a: {k: v for k, v in d.items() if k != "rows"} for a, d in result.items()}, indent=2
        )
    )
