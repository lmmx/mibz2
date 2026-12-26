#!/usr/bin/env python3
"""Check that T and D commute with the later source, then exercise them separately."""

from pathlib import Path
import argparse
import contextlib
import hashlib
import io
import os
import re
import shutil
import subprocess as sp
from unittest.mock import patch as override

import build
import stage
import local
from team import hooks, probe
from team import build as tb
from admission import build as db
from admission import run as dr
import library
import run
import codegen

CURRENT = "a60552acc7deef25c68515f50932acc87cb3634f"
CELLS = (("bare", "t"), ("bare", "d"), ("team", "base"), ("team", "t"), ("fs", "base"), ("fs", "d"))


def patch(tree, arm, old):
    """Reuse only the original interventions."""
    if arm == "base":
        return
    if arm == "d":
        db.apply(tree, check=old)
        return
    assert arm == "t"
    env = {**os.environ, "GIT_CEILING_DIRECTORIES": str(tree.parent)}
    sp.run(["git", "apply", "--no-index", tb.HERE / "t.patch"], cwd=tree, env=env, check=True)
    dst = tree / "src/placed/contiguous/budget/team.rs"
    dst.parent.mkdir(exist_ok=True)
    shutil.copyfile(tb.HERE / "team.rs", dst)
    if old:
        ids = sp.check_output(
            ["git", "hash-object", *tb.FILES], cwd=tree, env=env, text=True
        ).splitlines()
        assert ids == list(tb.FILES.values())


def fingerprint(tree):
    """Relative path and file bytes for the entire uninstrumented input."""
    return {
        p.relative_to(tree): hashlib.sha256(p.read_bytes()).digest()
        for p in tree.rglob("*")
        if p.is_file() and p.relative_to(tree) != Path("README.md")
    }


def setup(root):
    """Apply the published changes before and after each original intervention."""
    ids = sp.check_output(
        ["git", "rev-parse", *(f"{CURRENT}:{p}" for p in build.PROGRAM)], cwd=stage.ROOT, text=True
    ).splitlines()
    assert ids == list(build.PROGRAM.values())
    diff = sp.check_output(
        ["git", "diff", "--binary", stage.BASE, CURRENT, "--", *build.PROGRAM], cwd=stage.ROOT
    )
    raw = sp.check_output(["git", "archive", CURRENT, *build.PROGRAM, "README.md"], cwd=stage.ROOT)
    prereq = {}
    for arm in ("t", "d"):
        tree = root / f"first-{arm}"
        stage.stage(tree, "base", "bare", stage.BASE)
        patch(tree, arm, True)
        env = {**os.environ, "GIT_CEILING_DIRECTORIES": str(tree.parent)}
        sp.run(["git", "apply", "--no-index"], input=diff, cwd=tree, env=env, check=True)
        prereq[arm] = fingerprint(tree)
    for kind, arm in CELLS:
        tree = root / "build" / f"{kind}-{arm}"
        tree.mkdir(exist_ok=False)
        sp.run(["tar", "-xf", "-"], input=raw, cwd=tree, check=True)
        patch(tree, arm, False)
        if arm != "base":
            got = fingerprint(tree)
            assert got == prereq[arm]
            fields = tb.FILES if arm == "t" else db.IDS
            print(
                "commutes", kind, arm, len(got), *(got[Path(p)].hex() for p in fields), flush=True
            )
        if kind == "bare":
            stage.instrument(tree, "base", "public")
            build.test_reader(tree)
            if arm == "d":
                db.snapshots(tree)
        elif kind == "team":
            hooks.install(tree, arm)
            sp.run(
                ["rustfmt", "--edition", "2021", "src/placed/contiguous.rs"],
                cwd=tree,
                env=local.rust("default"),
                check=True,
            )
        else:
            assert kind == "fs"
            db.fake(tree, arm)


def compile_cell(root, layout, kind, arm):
    """Keep all six extra build trees distinct from the prior S/control comparison."""
    print("build", kind, arm, layout, flush=True)
    tree = root / "build" / f"{kind}-{arm}"
    local.build(tree, layout, kind, root / "out" / f"{kind}-build-{layout}-{arm}")


def disassemble(root, layout):
    """The published reader moved the plan into construct_ranks in both controls."""
    folder = root / "out" / f"dis-follow-{layout}"
    folder.mkdir()
    with (folder / "summary").open("x") as f, contextlib.redirect_stdout(f):
        ref = None
        for arm in ("base", "t", "d"):
            exe = local.driver(root, "bare", arm, layout, "ab")
            print(arm, layout)
            obj = sp.check_output(["objdump", "-dC", "--no-show-raw-insn", exe], text=True)
            seen = False
            linked = False
            for line in obj.splitlines():
                if h := codegen.HEADER.match(line):
                    seen = h[2].endswith("::try_program_ranks")
                elif (
                    seen
                    and (i := codegen.INSN.match(line))
                    and i[2].startswith(("call", "jmp"))
                    and i[3].endswith("::construct_ranks>")
                ):
                    linked = True
            assert linked
            with override.dict(codegen.SYMBOLS, {"plan": "::construct_ranks"}):
                got = codegen.inspect(exe, False, False, folder / f"{arm}.dis")
            if ref is None:
                assert len(got) == 9
                ref = got
            else:
                for k in sorted(ref):
                    print("same-opcodes" if got.get(k) == ref[k] else "inspect-delta", arm, k)


def suites(root, layout):
    """Give the reader test its explicit fixtures in all three full suites."""
    env = {
        "HANDOFF_BZ": str(stage.ROOT / "corpora/wikidata.bz2"),
        "HANDOFF_RAW": str(root / "inputs/wikidata.raw"),
    }
    with override.dict(os.environ, env):
        for arm in ("base", "t", "d"):
            if arm != "base":
                run.suites(root, layout, arm)
            library.check(root, arm, layout, 4)
        dr.features(root, layout)


def verify(root, layout):
    """Check each public response and compare all stable mechanical receipts."""
    out = root / "out"
    for arm in ("base", "t", "d"):
        for key, expected in (
            ("identity", 4),
            ("witness", 1),
            ("readers", 9),
            ("consistent", None),
            ("programs", 1),
        ):
            record = (out / f"{key}-{layout}-{arm}").read_text()
            (n,) = re.findall(r"test result: ok\. (\d+) passed; 0 failed", record)
            if expected is not None:
                assert int(n) == expected
            if key == "readers":
                facts = re.findall(r"reader (\d+) built=(\d+) retry=(\d+) bytes=(\d+)", record)
                assert facts == [(str(w), "232", "0", "209700196") for w in (1, 4)]
                assert record.count("spent walk expected and observed [2, 1]") == 1
                print(layout, arm, "reader first=232 retry=0 spent_walk=2,1")
            print(layout, arm, key, n)
        native = (out / f"policy-native-{layout}-{arm}").read_text()
        if "5 cores of 4 CPUs" in native:
            print(layout, arm, "native 5 cores of 4 CPUs")
        else:
            assert "test result: ok." in native
            print(layout, arm, "native policy passed")
    probe.verify_public(root, [layout])
    dr.public_check(out, layout)
    for kind, fn, expect in [
        ("T", lambda: probe.mechanism(root, [layout]), f"results-T/{layout}.txt"),
        ("D", lambda: dr.fs_check(out, layout), f"results-D/fs-{layout}.txt"),
    ]:
        tmp = io.StringIO()
        with contextlib.redirect_stdout(tmp):
            fn()
        data = tmp.getvalue()
        assert data == (build.HERE.parent / expect).read_text(), kind
        print(
            layout,
            kind,
            "mechanisms",
            len(data.splitlines()),
            hashlib.sha256(data.encode()).hexdigest(),
        )
    asm = (out / f"dis-follow-{layout}/summary").read_text().splitlines()
    assert sum(x.startswith(("same-opcodes", "inspect-delta")) for x in asm) == 18
    print(layout, "same-opcodes", sum(x.startswith("same-opcodes") for x in asm))
    for x in asm:
        if x.startswith("inspect-delta"):
            print(layout, x)


def main():
    """Run independent phases, preserving all previous results."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("scratch", type=Path)
    p.add_argument(
        "phase", choices=["stage", "build", "suites", "dis", "public", "team", "fs", "verify"]
    )
    p.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    p.add_argument(
        "--kinds", nargs="+", choices=["bare", "team", "fs"], default=["bare", "team", "fs"]
    )
    a = p.parse_args()
    root = build.setup(a.scratch.resolve())
    if a.phase == "stage":
        setup(root)
        return
    for layout in a.layouts:
        if a.phase == "build":
            for kind, arm in CELLS:
                if kind in a.kinds:
                    compile_cell(root, layout, kind, arm)
        elif a.phase == "suites":
            suites(root, layout)
        elif a.phase == "dis":
            disassemble(root, layout)
        elif a.phase == "public":
            probe.public(root, layout)
            dr.public(root, layout)
        elif a.phase == "team":
            for arm in probe.ARMS:
                for item in probe.FILES:
                    probe.trace(root, layout, arm, item)
        elif a.phase == "fs":
            for arm in dr.ARMS:
                dr.fs(root, layout, arm)
        elif a.phase == "verify":
            verify(root, layout)


if __name__ == "__main__":
    assert __debug__
    main()
