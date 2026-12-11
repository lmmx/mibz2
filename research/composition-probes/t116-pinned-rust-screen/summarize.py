#!/usr/bin/env python3
"""Audit Callgrind self costs and explicit rsp-operand traffic, retaining raw profiles."""

import collections, gzip, json, pathlib, re

HERE = pathlib.Path(__file__).resolve().parent


def pos(s, old):
    """Decode one compressed Callgrind position."""
    return old if s == "*" else old + int(s, 0) if s[0] in "+-" else int(s, 0)


def parse(arm, scope):
    """Verify self-event conservation and attribute explicit stack operands."""
    stack = {}
    assembly = HERE / f"results/{arm}.asm"
    asm = (
        assembly.read_text() if assembly.exists() else gzip.open(str(assembly) + ".gz", "rt").read()
    )
    for line in asm.splitlines():
        m = re.match(r"^\s*([0-9a-f]+):\s+(?:[0-9a-f]{2} )+\s*([a-z].*)$", line)
        if m and "(%rsp" in m[2] and not m[2].startswith(("lea", "nop")):
            stack[int(m[1], 16)] = m[2]
    path = HERE / f"results/{arm}-{scope}.callgrind"
    txt = path.read_text() if path.exists() else gzip.open(str(path) + ".gz", "rt").read()
    names = {"ob": {}, "fn": {}}
    obj = fn = ""
    address = linepos = 0
    arc = False
    got = [0] * 9
    rsp = [0] * 9
    byfn = collections.defaultdict(lambda: [0] * 9)
    for line in txt.splitlines():
        if line.startswith("events:"):
            events = line.split()[1:]
        if line.startswith("totals:"):
            footer = list(map(int, line.split()[1:]))
        if line.startswith("summary:"):
            total = list(map(int, line.split()[1:]))
        m = re.match(r"(c?ob|c?fn)=\((\d+)\)(?: (.*))?$", line)
        if m:
            kind, i, name = m.groups()
            group = kind.lstrip("c")
            if name is not None:
                names[group][i] = name
            if kind == "ob":
                obj = names[group][i]
            if kind == "fn":
                fn = names[group][i]
        if line.startswith("calls="):
            arc = True
            continue
        if not re.match(r"^(0x[0-9a-f]|[*+\-\d])", line):
            continue
        f = line.split()
        address = pos(f[0], address)
        linepos = pos(f[1], linepos)
        if arc:
            arc = False
            continue
        v = list(map(int, f[2:]))
        v += [0] * (9 - len(v))
        for i in range(9):
            got[i] += v[i]
            byfn[fn][i] += v[i]
            if obj.endswith("/tie_driver") and address in stack:
                rsp[i] += v[i]
    assert got == footer, (got, footer)
    return dict(
        events=events,
        attributed_totals=footer,
        summary_minus_attributed=[a - b for a, b in zip(total, footer)],
        totals=total,
        explicit_rsp_events=rsp,
        self_functions=dict(sorted(byfn.items(), key=lambda x: -x[1][0])),
    )


if __name__ == "__main__":
    result = {a: {s: parse(a, s) for s in ("walk", "whole")} for a in ("k4", "k8", "k16")}
    (HERE / "results/summary.json").write_text(json.dumps(result, indent=2) + "\n")
    for a, scopes in result.items():
        for s, d in scopes.items():
            print(a, s, "Ir", d["totals"][0], "rsp", d["explicit_rsp_events"][:3])
