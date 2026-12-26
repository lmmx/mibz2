#!/usr/bin/env python3
"""Compare the later parent's control to S, then compare each to its original records."""

import argparse
import contextlib
from pathlib import Path
import re
import subprocess as sp
from unittest.mock import patch
import build
import codegen
import inputs
import local
import read_s
import stage

FILES = inputs.PRIMARY + inputs.GUARDS


def suites(root, layout, arm):
    """Exercise the published reader, direct witness and identity guards."""
    tree = root / "build" / f"bare-{arm}"
    env = local.rust(layout)
    env.update(
        {
            "HANDOFF_BZ": str(stage.ROOT / "corpora/wikidata.bz2"),
            "HANDOFF_RAW": str(root / "inputs/wikidata.raw"),
            "MIBZ2_X4_CORPUS": str(stage.ROOT / "corpora/wikidata-x4.bz2"),
        }
    )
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
    for key, args in [
        ("readers", ["--lib", "settled_ranks_test::", "--", "--test-threads=1", "--nocapture"]),
        (
            "witness",
            [
                "--lib",
                "parallel::plan_tests::wikidata_x4_programs_accepted",
                "--",
                "--exact",
                "--ignored",
            ],
        ),
        ("identity", ["--test", "cpu_identity"]),
    ]:
        path = root / "out" / f"{key}-{layout}-{arm}"
        with path.open("x") as log:
            sp.run(cargo + args, stdout=log, stderr=sp.STDOUT, cwd=tree, env=env, check=True)
        print("tested", path.name, flush=True)


def exercise(root, layout, arm, phase):
    """Keep the public and per-block oracles on their own binaries."""
    for name in FILES:
        print(phase, layout, arm, name, flush=True)
        data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
        raw = root / "inputs" / f"{name}.raw"
        if phase == "public":
            local.valid(root, layout, arm, name, data, raw)
        else:
            local.audit(root, layout, arm, name, data, raw)
    if phase == "public":
        local.mutants(root, layout, arm)


def disassemble(root, layout):
    """Check whether rustc has moved the plan body into construct_ranks."""
    # A second caller can lead rustc to outline construct_ranks. In that
    # case require explicit calls from program construction to the new
    # symbol and from that symbol to the writer (and S recovery).
    out = root / "out" / f"dis-{layout}"
    out.mkdir()
    with (out / "summary").open("x") as f, contextlib.redirect_stdout(f):
        sigs = []
        for arm in local.ARMS:
            exe = local.driver(root, "bare", arm, layout, "ab")
            obj = sp.check_output(["objdump", "-dC", "--no-show-raw-insn", exe], text=True)
            graph = {}
            src = None
            for line in obj.splitlines():
                if m := codegen.HEADER.match(line):
                    src = m[2]
                    if src.endswith(("::construct_ranks", "::try_program_ranks")):
                        graph[src] = []
                    else:
                        src = None
                elif src and (i := codegen.INSN.match(line)) and i[2].startswith(("call", "jmp")):
                    graph[src].append(i[3])
            print(layout, arm)
            found = [n for n in graph if n.endswith("::construct_ranks")]
            alternate = {}
            if found:
                (fn,) = found
                assert any(
                    dst.endswith(fn + ">")
                    for n, arcs in graph.items()
                    if n.endswith("::try_program_ranks")
                    for dst in arcs
                ), graph.keys()
                print("program ->", fn)
                alternate = {"plan": "::construct_ranks"}
            with patch.dict(codegen.SYMBOLS, alternate):
                sigs.append(codegen.inspect(exe, arm == "s", False, out / f"{arm}.dis"))
        for k in sorted(sigs[0].keys() & sigs[1].keys()):
            print("same-opcodes" if sigs[0][k] == sigs[1][k] else "inspect-delta", k)


def verify(orig, out, layout):
    """Compare stable block facts, mutation output and code shapes across parents."""
    for arm in local.ARMS:
        validated = checked = hits = 0
        for name in FILES:
            path = f"{name}-{arm}"
            valid = f"valid-{layout}"
            blocks = f"blocks-{layout}"
            for folder in (valid, blocks):
                read_s.match(orig / folder / path, out / folder / path)
            read_s.match(out / valid / path, out / valid / f"{name}-base")
            validated += len((out / valid / path).read_text().splitlines())
            seq = list(read_s.parse_blocks(out / blocks / path))
            raw = list(read_s.parse_blocks(out / blocks / f"{name}-base"))
            assert seq and list(map(read_s.stable, seq)) == list(map(read_s.stable, raw))
            checked += len(seq)
            hits += sum(r["recovered"] for r in seq)
        assert validated == 34 and checked == 6166
        errors = f"errors-{layout}"
        for ext in ("", ".raw"):
            read_s.match(orig / errors / ("base" + ext), out / errors / (arm + ext))
        rows = (out / errors / arm).read_text().splitlines()
        assert len(rows) == 2084 and sum(r.split()[1] == "ok" for r in rows) == 58
        print(
            layout,
            arm,
            "public",
            validated,
            "blocks",
            checked,
            "recoveries",
            hits,
            "mutations",
            len(rows),
        )
        for key in ("readers", "witness", "identity"):
            data = (out / f"{key}-{layout}-{arm}").read_text()
            n = int(re.search(r"test result: ok. (\d+) passed; 0 failed", data)[1])
            assert n >= 1
            print(layout, arm, key, n)
            if key == "readers":
                actual = re.findall(r"reader (\d+) built=(\d+) retry=(\d+) bytes=(\d+)", data)
                assert [int(a[0]) for a in actual] == [1, 4]
                assert all(int(a[1]) > 0 and int(a[3]) == 209700196 for a in actual)
                print("reader n first retry bytes", actual)
                assert "spent walk expected and observed [2, 1]" in data
    print("compare assembly", f"dis-{layout}/summary")

    def signatures(path):
        return [
            (p[0], *p[2:4])
            for p in map(str.split, path.read_text().splitlines())
            if p[4:5] == ["vpmaskmovd"]
        ]

    original = signatures(build.HERE.parent / f"results-S/assembly-public-{layout}.txt")
    current = signatures(out / f"dis-{layout}/summary")
    assert len(current) == 19
    for prev, now in zip(original, current, strict=True):
        assert prev[0] == now[0]
        if prev != now:
            print("source drift", *prev, "->", *now)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("phase", choices=["dis", "audit", "public", "suites", "verify"])
    p.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    p.add_argument("--arms", nargs="+", choices=local.ARMS, default=local.ARMS)
    a = p.parse_args()
    source = a.root.resolve()
    root = build.setup(source)
    for layout in a.layouts:
        if a.phase == "verify":
            verify(source / "out", root / "out", layout)
        elif a.phase == "dis":
            disassemble(root, layout)
        else:
            for arm in a.arms:
                if a.phase == "suites":
                    suites(root, layout, arm)
                else:
                    exercise(root, layout, arm, a.phase)
