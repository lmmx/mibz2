"""Partition self events; include strict callees, never just the old caller."""

from collections import defaultdict
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
result = {}
for arm in ("base", "minimal", "mirrored", "hoisted"):
    path = HERE / "results" / f"{arm}-instr.callgrind"
    if not path.exists():
        continue
    names = {}
    totals = defaultdict(lambda: [0] * 9)
    current = ""
    arc = False
    for line in path.read_text().splitlines():
        m = re.match(r"(c?fn)=\((\d+)\)(?: (.*))?$", line)
        if m:
            kind, ident, name = m.groups()
            if name is not None:
                names[ident] = name
            if kind == "fn":
                current = ident
        if line.startswith("summary: "):
            summary = list(map(int, line.split()[1:]))
        if line.startswith("calls="):
            arc = True
            continue
        if not re.match(r"^(0x[0-9a-f]|[*+\-\d])", line):
            continue
        if arc:
            arc = False
            continue
        values = list(map(int, line.split()[2:])) + [0] * 9
        for i in range(9):
            totals[current][i] += values[i]
    assert [sum(row[i] for row in totals.values()) for i in range(9)] == summary
    result[arm] = {
        names[key]: row for key, row in sorted(totals.items(), key=lambda item: -item[1][0])
    }
(HERE / "results/function-costs.json").write_text(json.dumps(result, indent=2) + "\n")
for arm, rows in result.items():
    print(arm)
    for name, row in list(rows.items())[:4]:
        print(name, row[:3])
