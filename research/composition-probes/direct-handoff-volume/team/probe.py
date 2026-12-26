#!/usr/bin/env python3
"""Collect or verify true thread identities and exact block/byte/error equality. No timers."""

import argparse
import contextlib
from pathlib import Path
import subprocess as sp
import build  # noqa: F401  (sets the path to shared drivers)
import codegen
import inputs
import library
import local
import read_s
import stage

FILES = inputs.PRIMARY + inputs.GUARDS
ARMS = ["base", "t"]
TRANSFER = ["wikidata-x4", "held-256"]
NAMES = "request scanners workers epochs starts reused channels reports accepted retired plans bytes".split()
FAULTS = [
    (1, 1),
    (1, 4),
    (1, 9),
    (2, 0),
    (2, 1),
    (2, 9),
    (3, 1),
    (3, 9),
    (4, 1),
    (4, 9),
    (5, 1),
    (5, 4),
    (5, 9),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
]


def modes(arm, name):
    if name in TRANSFER:
        return ["1", "8", "10", "20"]
    if name == "wikidata":
        return (["faults"] if arm == "t" else []) + ["10", "grow"]
    return ["10"]


def trace(root, layout, arm, name):
    logs = root / "out" / f"team-{layout}"
    logs.mkdir(exist_ok=True)
    data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
    raw = root / "inputs" / f"{name}.raw"
    cmd = [local.driver(root, "team", arm, layout), data, raw, *modes(arm, name)]
    with (
        (logs / f"{name}-{arm}").open("x") as out,
        (logs / f"{name}-{arm}.stderr").open("x") as err,
    ):
        sp.run(cmd, check=True, stdout=out, stderr=err, timeout=1800)


def verify_trace(root, layout, arm, name):
    # Only the post-call reader sees the control's decoded block records.
    proof = root / "out" / f"blocks-{layout}" / f"{name}-base"
    rows = list(read_s.parse_blocks(proof))
    lines = (root / "out" / f"team-{layout}" / f"{name}-{arm}").read_text().splitlines()
    stream = iter(lines)
    sequence = modes(arm, name)
    if "faults" in sequence:
        sequence.insert(1, "retry")
    for mode in sequence:
        if mode == "faults":
            for kind, i in FAULTS:
                assert next(stream) == f"fault {kind} {i} joined"
            for w in (1, 10):
                assert next(stream) == f"dense {w} refused before work"
            print("failures", layout, arm, len(FAULTS), "joined", 2, "dense refused")
            continue
        if mode == "retry":
            which, n = next(stream).split()
            assert which == "retried" and int(n) > 1
            print(layout, "single growth refusal, reservation attempts", n)
        fields = next(stream).split()
        assert fields[0] == "call"
        values = list(map(int, fields[1:]))
        d = dict(zip(NAMES, values, strict=True))
        assert d["plans"] == len(rows) and d["bytes"] == sum(row["len"] for row in rows)
        assert d["request"] == (4 if mode == "grow" else 10 if mode == "retry" else int(mode))
        w, active, e = [d[k] for k in ("scanners", "workers", "epochs")]
        assert w == min(10, d["request"]) and 1 <= active <= w and e >= 1
        if mode in ("grow", "retry"):
            assert e > 1
        if name in TRANSFER:
            assert active == w
        if name == "wikidata-x4":
            assert e == 1 and len(rows) == 1724
        if name == "onebyte":
            assert active == 2
        if name == "text":
            assert active == 8
        new = arm == "t"
        assert d["starts"] == w - 1 + (e - int(new)) * (active - 1)
        assert d["reused"] == (active if new else 1)
        assert values[6:10] == ([w, w - 1, active - 1, w - active] if new and w > 1 else [0] * 4)
        for row in rows:
            actual = next(stream).split()
            wanted = [str(row[k]) for k in ("block", "bit", "end", "level", "crc", "len")]
            assert actual == wanted, (name, arm, mode, wanted, actual)
        print("verified", layout, name, arm, *values)
        if mode != "retry":
            yield mode, d
    assert next(stream, None) is None


def mechanism(root, layouts):
    print("verified layout input arm", *NAMES)
    for layout in layouts:
        for name in FILES:
            pair = [dict(verify_trace(root, layout, arm, name)) for arm in ARMS]
            assert pair[0].keys() == pair[1].keys()
            for mode, a in pair[0].items():
                b = pair[1][mode]
                keys = "request scanners workers epochs plans bytes".split()
                assert all(a[k] == b[k] for k in keys), (name, mode, a, b)
                if name in ("wikidata-x4", "wikidata-distinct") and mode == "10":
                    cut = a["starts"] - b["starts"]
                    assert cut == 9
                    us = (
                        4 * b["channels"] + 1.1 * b["reports"] + 10 * (b["accepted"] + b["retired"])
                    )
                    # One extra short vector of stripe results beside the sender vector.
                    us += 1
                    gross = 690 * cut / 9
                    stress = gross - 2 * us
                    assert stress >= 300
                    print(
                        "paper",
                        layout,
                        name,
                        f"launches_removed={cut} handoff_us={us:.1f}",
                        f"net_us={gross - us:.1f} double_cost_net_us={stress:.1f}",
                    )


def public(root, layout):
    for name in FILES:
        print(layout, name, flush=True)
        data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
        local.valid(root, layout, "t", name, data, root / "inputs" / f"{name}.raw")
    local.mutants(root, layout, "t")


def verify_public(root, layouts):
    out = root / "out"
    total = 0
    for layout in layouts:
        for name in FILES:
            logs = out / f"valid-{layout}"
            read_s.match(logs / f"{name}-t", logs / f"{name}-base")
            rows = (logs / f"{name}-t").read_text().splitlines()
            assert len(rows) == (7 if name == "wikidata" else 5 if name in inputs.PRIMARY else 2)
            total += len(rows)
        errors = out / f"errors-{layout}"
        for ext in ("", ".raw"):
            read_s.match(errors / ("base" + ext), errors / ("t" + ext))
        rows = (errors / "t").read_text().splitlines()
        ok = sum(row.split()[1] == "ok" for row in rows)
        assert (len(rows), ok) == (2084, 58)
        print(
            layout,
            len(rows) - ok,
            "same errors",
            ok,
            "same successful bytes",
            inputs.digest(errors / "t"),
            inputs.digest(errors / "t.raw"),
        )
        lib = (out / f"consistent-{layout}-t").read_text()
        assert "test result: ok." in lib and "FAILED" not in lib
        witness = (out / f"programs-{layout}-t").read_text()
        assert "1 passed; 0 failed" in witness
        print(layout, lib.split("test result: ok. ")[1].split("; finished")[0], "x4 witness passed")
    print("valid calls", total, "T, matching unchanged control")


def disassemble(root, layout):
    dest = root / "out" / f"dis-team-{layout}"
    dest.mkdir()
    logs = []
    with (dest / "summary").open("x") as f, contextlib.redirect_stdout(f):
        for arm in ARMS:
            binary = local.driver(root, "bare", arm, layout, "ab")
            print(arm, layout)
            logs.append(codegen.inspect(binary, False, False, dest / f"{arm}.dis"))
        assert logs[0].keys() == logs[1].keys()
        for k in sorted(logs[0]):
            print("same-opcodes" if logs[0][k] == logs[1][k] else "inspect-delta", k)
    if logs[0] != logs[1]:
        raise ValueError("inspect disassembly and any kernel change")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("phase", choices=["dis", "public", "lib", "trace", "mechanism", "verify-public"])
    p.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    p.add_argument("--arms", nargs="+", choices=ARMS, default=ARMS)
    a = p.parse_args()
    root = a.root.resolve()
    if a.phase == "mechanism":
        mechanism(root, a.layouts)
    elif a.phase == "verify-public":
        verify_public(root, a.layouts)
    else:
        for layout in a.layouts:
            if a.phase == "dis":
                disassemble(root, layout)
            elif a.phase == "lib":
                library.check(root, "t", layout, 4)
            elif a.phase == "public":
                public(root, layout)
            elif a.phase == "trace":
                for arm in a.arms:
                    for item in FILES:
                        print("trace", layout, arm, item, flush=True)
                        trace(root, layout, arm, item)
