#!/usr/bin/env python3
"""Sum self costs (never call-arc costs); keep full file/function/line attribution."""

import collections
import gzip
import json
import re
import sys
from pathlib import Path


def parse(path):
    """Parse compressed Callgrind self costs and verify the program totals."""
    names = {"file": {}, "fn": {}}
    file = fn = ""
    pos = 0
    arc = False
    rows = collections.defaultdict(lambda: [0] * 9)
    total = [0] * 9
    source = Path(path)
    if not source.exists():
        source = source.with_name(source.name + ".gz")
    content = (
        gzip.decompress(source.read_bytes()).decode()
        if source.suffix == ".gz"
        else source.read_text()
    )
    for line in content.splitlines():
        if line.startswith("summary: "):
            total = list(map(int, line.split()[1:]))
        match = re.match(r"(fl|fi|fe|fn|cfi|cfl|cfn)=\((\d+)\)(?: (.*))?$", line)
        if match:
            key, i, name = match.groups()
            kind = "fn" if key in ("fn", "cfn") else "file"
            if name is not None:
                names[kind][i] = name
            if key.startswith("c"):
                continue
            if kind == "file":
                file = names[kind][i]
            else:
                fn = names[kind][i]
            continue
        if line.startswith("calls="):
            arc = True
            continue
        if not re.match(r"^[*+\-\d]", line):
            continue
        fields = line.split()
        p = fields[0]
        pos = pos if p == "*" else pos + int(p) if p[0] in "+-" else int(p)
        if arc:
            arc = False
            continue
        vals = list(map(int, fields[1:]))
        row = rows[(file, fn, pos)]
        for i, n in enumerate(vals):
            row[i] += n
    got = [sum(v[i] for v in rows.values()) for i in range(9)]
    assert got == total, (got, total)
    funcs = collections.defaultdict(lambda: [0] * 9)
    for (_, fn, _), values in rows.items():
        for i, n in enumerate(values):
            funcs[fn][i] += n
    return {
        "events": ["Ir", "Dr", "Dw", "I1mr", "D1mr", "D1mw", "ILmr", "DLmr", "DLmw"],
        "totals": total,
        "functions": dict(sorted(funcs.items(), key=lambda kv: -kv[1][0])),
        "rows": [
            {"file": f, "function": fn, "line": p, "cost": v}
            for (f, fn, p), v in sorted(rows.items())
        ],
    }


if __name__ == "__main__":
    print(json.dumps(parse(sys.argv[1]), indent=2))
