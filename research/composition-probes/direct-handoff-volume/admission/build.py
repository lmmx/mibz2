#!/usr/bin/env python3
"""Stage only a private decoder archive for the direct admission read experiment."""

import argparse
import os
from pathlib import Path
import subprocess as sp
import sys
import textwrap

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import local
import stage
from team import hooks

IDS = {
    "src/lib.rs": "a4b5753197c360d08edd8532c77cc38704481eed",
    "src/parallel.rs": "534e0c0c7821ab940835f6da94b7f4ecfb18223c",
}


def apply(tree, check=True):
    env = {**os.environ, "GIT_CEILING_DIRECTORIES": str(tree.resolve().parent)}
    sp.run(["git", "apply", "--no-index", HERE / "d.patch"], cwd=tree, env=env, check=True)
    ids = sp.check_output(["git", "hash-object", *IDS], cwd=tree, env=env, text=True).splitlines()
    if check and ids != list(IDS.values()):
        raise ValueError(ids)


def snapshots(tree):
    body = textwrap.indent((HERE / "snapshot.rs").read_text(), "        ")
    src = tree / "src/parallel.rs"
    header = "mod plan_tests {\n    use super::*;\n"
    module = '    #[cfg(all(target_os = "linux",target_arch = "x86_64"))]\n    mod snapshot {\n'
    src.write_text(stage.once(src.read_text(), header, header + module + body + "    }\n"))


def fake(tree, arm):
    # Reuse the scan, plan and finish hooks from the unchanged team control.
    hooks.install(tree, "base")
    src = tree / "src/parallel.rs"
    s = src.read_text()
    start = s.index("impl Fs for RealFs {")
    end = s.index("\n}\n", start) + 3
    s = s[:start] + (HERE / "fs.rs").read_text() + s[end:]
    src.write_text(s)
    public = (HERE.parent / "public.rs").read_text()
    mutants = public[public.index("fn mutants(") : public.index("fn main()")]
    # Preserve the exact mutation protocol, but take discovery instead of overriding it.
    mutants = stage.once(
        mutants,
        """        let result = parallel::with_machine(Machine::of(10, 2, 20 << 20), || {
            mibz2::decode_parallel(&buf, 10)
        });""",
        """        trial::start();
        let result = mibz2::decode_parallel(&buf, 10);""",
    )
    code = (HERE / "check.rs").read_text()
    body = stage.once(
        code, "const LEAN: bool = false;", "const LEAN: bool = " + str(arm == "d").lower() + ";"
    )
    (tree / "examples/handoff.rs").write_text(body + "\n" + mutants)


def install(tree, arm, kind):
    if arm not in ("base", "d"):
        raise ValueError(arm)
    stage.stage(tree, "base", "public" if kind == "bare" else "bare", stage.BASE)
    if arm == "d":
        apply(tree)
    if kind == "bare" and arm == "d":
        snapshots(tree)
    elif kind == "fs":
        fake(tree, arm)
    else:
        raise ValueError((arm, kind))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("phase", choices=["stage", "build", "check"])
    p.add_argument("--kind", choices=["bare", "fs"], default="bare")
    p.add_argument("--arms", nargs="+", choices=["base", "d"], default=["d"])
    p.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    a = p.parse_args()
    for arm in a.arms:
        root = a.root.resolve()
        tree = root / "build" / f"{a.kind}-{arm}"
        if a.phase == "stage":
            install(tree, arm, a.kind)
        elif a.phase == "check":
            for features in [[], ["--no-default-features"]]:
                sp.run(
                    [
                        "cargo",
                        "check",
                        "--lib",
                        "--tests",
                        "--release",
                        "--locked",
                        "--offline",
                        "--target-dir",
                        "target-check",
                        "-j",
                        "1",
                        *features,
                    ],
                    cwd=tree,
                    env=local.rust("default"),
                    check=True,
                )
        else:
            for layout in a.layouts:
                print(a.kind, arm, layout, flush=True)
                local.build(tree, layout, a.kind, root / "out" / f"{a.kind}-build-{layout}-{arm}")
