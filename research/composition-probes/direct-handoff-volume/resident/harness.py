#!/usr/bin/env python3
"""Insert the same untimed markers in both staged implementations of the public call."""

import argparse
from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from team import build
import inputs
import local
import stage

ARMS = ["base", "t"]
FILES = [inputs.PRIMARY[i] for i in (1, 3, 0, 2)]
TAGS = "initial entry reserved work carry shrunk returned verified freed".split()


def insert(text, key, before=None, after=None):
    """Inject around a unique source line while preserving its position in a scope."""
    (anchor,) = [row for row in text.splitlines() if key in row]
    indent = anchor[: len(anchor) - len(anchor.lstrip())]
    return stage.once(
        text, anchor, "\n".join(indent + line for line in (before, anchor.lstrip(), after) if line)
    )


def stage_observer(tree, arm):
    """Keep the verified T patch separate from the observer."""
    build.install(tree, arm, "bare", stage.BASE)
    src = tree / "src"
    with (src / "lib.rs").open("a") as f:
        f.write("\n#[doc(hidden)]\npub mod observe;\n")
    shutil.copyfile(HERE / "observe.rs", src / "observe.rs")

    def dst(tag):
        return f'crate::observe::sample("{tag}", &dst, dst.capacity());'

    p = src / "placed/contiguous/budget.rs"
    s = insert(p.read_text(), "first(shape.capacity.min(limit))?;", after=dst("reserved"))
    s = insert(s, "drop(carry);", before=dst("work"), after=dst("carry"))
    s = insert(s, "dst.shrink_to_fit();", after=dst("shrunk"))
    p.write_text(s)
    p = tree / "examples/handoff.rs"
    s = insert(
        p.read_text(),
        "let (output, path) = parallel::with_machine",
        before='mibz2::observe::sample("initial", &[], 0);\n        mibz2::observe::sample("entry", &[], 0);',
    )
    s = insert(
        s,
        "verify(&output, raw);",
        before='mibz2::observe::sample("returned", &output, output.capacity());',
        after='mibz2::observe::sample("verified", &output, output.capacity());',
    )
    s = stage.once(
        s,
        "            output.len()\n        );",
        '            output.len()\n        );\n        drop(output);\n        mibz2::observe::sample("freed", &[], 0);',
    )
    p.write_text(s)


def add_presence(tree):
    """Add the subsequent experiment only to fresh, separately staged trees."""
    src = tree / "src"
    (src / "observe").mkdir()
    shutil.copyfile(HERE / "pages.rs", src / "observe/pages.rs")
    file = src / "observe.rs"
    s = file.read_text()
    s = stage.once(s, "fn counts()", "mod pages;\n\nfn counts()")
    anchor = '    let (minor, major) = counts();\n    writeln!(log, "end '
    s = stage.once(s, anchor, "    pages::record(name, bytes);\n" + anchor)
    file.write_text(s)


def record(scratch, arm, layout, name, kind):
    """One verifier call per process. All maps remain under the scratch root."""
    job = scratch / "out" / kind / f"{name}-{arm}-{layout}"
    folder = job / "samples" if kind == "presence" else job
    folder.mkdir(parents=True)
    src = inputs.compressed(stage.ROOT / "corpora", scratch / "guards", scratch / "inputs", name)
    raw = scratch / "inputs" / f"{name}.raw"
    binary = local.driver(scratch, kind, arm, layout)
    print(job.name, flush=True)
    with (folder / "log").open("x") as out:
        sp.run([binary, "valid", src, raw, "10"], cwd=folder, stdout=out, check=True)
    assert (folder / "log").read_text() == f"{src.name} 10 eligible {raw.stat().st_size}\n"
    assert sorted(f.name for f in folder.iterdir()) == sorted([*TAGS, "log"])
    if kind == "presence":
        assert {f.name for f in job.iterdir()} == {"samples", *TAGS[2:-1]}


if __name__ == "__main__":
    assert __debug__
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("scratch", type=Path)
    p.add_argument("phase", choices=["stage", "build", "run"])
    p.add_argument("--arms", choices=ARMS, nargs="+", default=ARMS)
    p.add_argument("--layouts", choices=local.LAYOUTS, nargs="+", default=local.LAYOUTS)
    p.add_argument("--names", choices=FILES, nargs="+", default=FILES)
    p.add_argument("--presence", action="store_true", help="also record present and swapped bits")
    args = p.parse_args()
    scratch = args.scratch.resolve()
    kind = "presence" if args.presence else "resident"
    for arm in args.arms:
        tree = scratch / "build" / f"{kind}-{arm}"
        if args.phase == "stage":
            stage_observer(tree, arm)
            if args.presence:
                add_presence(tree)
            continue
        for layout in args.layouts:
            if args.phase == "build":
                print("building", arm, layout, flush=True)
                version = sp.check_output(
                    ["rustc", "-V"], cwd=tree, env=local.rust(layout), text=True
                )
                assert version.strip() == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
                log = scratch / "out" / f"{kind}-build-{layout}-{arm}"
                local.build(tree, layout, kind, log)
            else:
                for name in args.names:
                    record(scratch, arm, layout, name, kind)
