#!/usr/bin/env python3
"""Stage the scanner handoff on the unmodified base. The working tree stays unchanged."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import stage
import local

FILES = {
    "src/placed/contiguous.rs": "88b410eb39f773f85eb23bb797f41e88390ce499",
    "src/placed/contiguous/budget.rs": "3712d3a1c803d48855105586f765d178def2cdec",
    "src/placed/contiguous/budget/team.rs": "07b31757f97b6cd74426276b73dd67e950db2ba1",
}


def install(tree, arm, kind, rev=stage.BASE):
    stage.stage(tree, "base", "public" if kind == "bare" else "bare", rev)
    if arm == "t":
        env = {**os.environ, "GIT_CEILING_DIRECTORIES": str(tree.resolve().parent)}
        sp.run(["git", "apply", "--no-index", HERE / "t.patch"], cwd=tree, env=env, check=True)
        dst = tree / "src/placed/contiguous/budget/team.rs"
        dst.parent.mkdir(exist_ok=True)
        shutil.copyfile(HERE / "team.rs", dst)
        ids = sp.check_output(
            ["git", "hash-object", *FILES], cwd=tree, env=env, text=True
        ).splitlines()
        if ids != list(FILES.values()):
            raise ValueError(ids)
    elif arm != "base":
        raise ValueError(arm)
    if kind == "team":
        import hooks

        hooks.install(tree, arm)
        sp.run(["rustfmt", "--edition", "2021", "src/placed/contiguous.rs"], cwd=tree, check=True)
    elif kind != "bare":
        raise ValueError(kind)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("phase", choices=["stage", "build"])
    parser.add_argument("--kind", choices=["bare", "team"], default="bare")
    parser.add_argument("--arms", nargs="+", choices=["base", "t"], default=["t"])
    parser.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    args = parser.parse_args()
    root = args.root.resolve()
    for arm in args.arms:
        tree = root / "build" / f"{args.kind}-{arm}"
        if args.phase == "stage":
            install(tree, arm, args.kind)
        else:
            for layout in args.layouts:
                print("build", tree, layout, flush=True)
                local.build(
                    tree, layout, args.kind, root / "out" / f"{args.kind}-build-{layout}-{arm}"
                )
