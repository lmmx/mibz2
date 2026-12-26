#!/usr/bin/env python3
"""Verify D on the frozen release roles. Files under out/ are append-only by cell."""

import argparse
import contextlib
from pathlib import Path
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import stage
import codegen
import inputs
import library
import local
import read_s

FILES = inputs.PRIMARY + inputs.GUARDS
ARMS = ["base", "d"]


def features(root, layout):
    """Check machine fact transitions and CPU identity policy in the staged crate."""
    tree = root / "build/bare-d"
    env = local.rust(layout)
    for label, args in [
        ("snapshot", ["--lib", "snapshot::", "--test-threads=1", "--nocapture"]),
        ("identity", ["--test", "cpu_identity"]),
    ]:
        with (root / "out" / f"d-{label}-{layout}").open("x") as log:
            cargo = [
                "cargo",
                "test",
                "--offline",
                "--locked",
                "--release",
                "-j",
                "1",
                "--target-dir",
                f"target-{layout}",
            ]
            if label == "snapshot":
                args.insert(2, "--")
            sp.run(cargo + args, cwd=tree, env=env, check=True, stdout=log, stderr=sp.STDOUT)


def public(root, layout):
    """Exercise the public implementation, including all malformed streams."""
    for name in FILES:
        print("bare", layout, name, flush=True)
        data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
        local.valid(root, layout, "d", name, data, root / "inputs" / f"{name}.raw")
    local.mutants(root, layout, "d")


def widths(name):
    """Start with cold direct admission and include two later shaped requests on ×4."""
    return [10, 20, 1, 8] if name == "wikidata-x4" else [10]


def fs(root, layout, arm):
    """Replace only the filesystem so that discovery runs with a complete topology."""
    logs = root / "out" / f"fs-{layout}"
    logs.mkdir(exist_ok=True)
    binary = local.driver(root, "fs", arm, layout)
    for name in [*FILES, "mutants"]:
        key = f"{name}-{arm}"
        print("synthetic", layout, key, flush=True)
        if name == "mutants":
            args = [name, root / "inputs/cases.bin", logs / f"{key}.raw"]
        else:
            data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
            args = ["valid", data, root / "inputs" / f"{name}.raw", *map(str, widths(name))]
        with (logs / key).open("x") as f, (logs / f"{key}.calls").open("x") as trace:
            sp.run([binary, *args], stdout=f, stderr=trace, check=True, timeout=1800)


def dis(root, layout):
    """Compare ordinary decoder code generation independently of the fixture."""
    dest = root / "out" / f"dis-admission-{layout}"
    dest.mkdir()
    with (dest / "summary").open("x") as log, contextlib.redirect_stdout(log):
        got = []
        for arm in ARMS:
            print(arm, layout)
            got.append(
                codegen.inspect(
                    local.driver(root, "bare", arm, layout, "ab"), False, False, dest / f"{arm}.dis"
                )
            )
        assert got[0].keys() == got[1].keys()
        for k in sorted(got[0]):
            print("same-opcodes" if got[0][k] == got[1][k] else "inspect-delta", k)
        assert got[0] == got[1]


def fs_check(out, layout):
    """Compare public outputs, touched blocks, control counts and mutations."""
    logs = out / f"fs-{layout}"
    for name in FILES:
        rows = list(read_s.parse_blocks(out / f"blocks-{layout}" / f"{name}-base"))
        read_s.match(logs / f"{name}-base", logs / f"{name}-d")
        blocks = iter((logs / f"{name}-d").read_text().splitlines())
        calls = []
        for arm in ARMS:
            calls.append((logs / f"{name}-{arm}.calls").read_text().splitlines())
        for n, left, right in zip(widths(name), *calls, strict=True):
            result = []
            for log in (left, right):
                tag, request, reads, dirs, size = log.split()
                assert (
                    tag == "calls"
                    and int(request) == n
                    and int(size) == sum(r["len"] for r in rows)
                )
                result.append((int(reads), int(dirs)))
            (a, x), (b, y) = result
            assert x == y
            print("public-files", layout, name, n, a, b, x, a - b, len(rows), size)
            if n < 10:
                continue
            assert a - b == (124 if n == 10 else 41)
            first = next(blocks).split()
            assert first[0:3] == ["call", str(n), "10"] and first[-2:] == [str(len(rows)), size]
            for row in rows:
                expected = [str(row[k]) for k in ["block", "bit", "end", "level", "crc", "len"]]
                observed = next(blocks).split()
                assert observed == expected, (name, n, observed, expected)
        assert next(blocks, None) is None
    for arm in ARMS:
        note = (logs / f"mutants-{arm}.calls").read_text().strip().split()
        assert note[0] == "mutants" and len(note) == 3
        print(layout, arm, *note)
        for ext in ("", ".raw"):
            read_s.match(logs / (f"mutants-{arm}" + ext), out / f"errors-{layout}" / ("base" + ext))


def public_check(out, layout):
    """Verify ordinary calls and extract decision and policy checks without timings."""
    errors = out / f"errors-{layout}"
    for ext in ("", ".raw"):
        read_s.match(errors / ("d" + ext), errors / ("base" + ext))
    lines = (errors / "d").read_text().splitlines()
    assert len(lines) == 2084 and sum(row.split()[1] == "ok" for row in lines) == 58
    logs = out / f"valid-{layout}"
    total = 0
    for name in FILES:
        read_s.match(logs / f"{name}-base", logs / f"{name}-d")
        total += len((logs / f"{name}-d").read_text().splitlines())
    assert total == 34
    print(
        layout,
        "unmodified matrix",
        total,
        "mutations",
        len(lines),
        inputs.digest(errors / "d"),
        inputs.digest(errors / "d.raw"),
    )
    for k in ["consistent", "programs", "policy-native"]:
        lines = (out / f"{k}-{layout}-d").read_text().splitlines()
        if k == "policy-native" and "5 cores of 4 CPUs" in lines:
            print(layout, k, "5 cores of 4 CPUs")
        else:
            (result,) = [l for l in lines if l.startswith("test result: ok.")]
            print(layout, k, result.split("; finished")[0])
    for k in ["identity", "snapshot"]:
        lines = (out / f"d-{k}-{layout}").read_text().splitlines()
        (result,) = [l for l in lines if l.startswith("test result: ok.")]
        assert int(result.split("ok. ")[1].split()[0]) == (4 if k == "identity" else 2)
        print(layout, k, result.split("; finished")[0])
        if k == "identity":
            names = sorted(
                x.split()[1] for x in lines if x.startswith("test ") and x.endswith(" ... ok")
            )
            assert len(names) == 4
            print(layout, "checks", *names)
        else:
            data = [x.split(" ... ")[-1] for x in lines]
            data = [x for x in data if x.startswith(("decisions ", "reads ", "followed-by-full "))]
            assert len(data) == 13 and data[0] == "decisions 16272 eligible=84 fixtures=113"
            for row in data:
                print(layout, row)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument(
        "phase", choices=["features", "dis", "lib", "public", "fs", "fs-check", "public-check"]
    )
    p.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    p.add_argument("--arms", nargs="+", choices=ARMS, default=ARMS)
    a = p.parse_args()
    root = a.root.resolve()
    for layout in a.layouts:
        if a.phase == "fs":
            for arm in a.arms:
                fs(root, layout, arm)
        elif a.phase == "lib":
            library.check(root, "d", layout, 4)
        elif a.phase == "features":
            features(root, layout)
        elif a.phase == "public":
            public(root, layout)
        elif a.phase == "dis":
            dis(root, layout)
        elif a.phase == "fs-check":
            fs_check(root / "out", layout)
        elif a.phase == "public-check":
            public_check(root / "out", layout)
