#!/usr/bin/env python3
"""Trace only the public verifier and its own threads. Store no timing observations."""

import argparse
import itertools
from pathlib import Path
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import inputs
import local
import stage

ARMS = ["base", "t"]
X4, PREFIX = "wikidata-x4", "held-256"
CASES = [(PREFIX, 10), (X4, 10), (X4, 20), (X4, 1), (X4, 8)]
CALLS = (
    "openat,clone,clone3,exit,exit_group,mmap,mremap,munmap,madvise,mprotect,"
    "sigaltstack,set_robust_list,rseq,futex"
)


def files(scratch, name):
    """Bind the compressed input and the independently decoded reference."""
    raw = scratch / "inputs" / (name + ".raw")
    source = inputs.compressed(stage.ROOT / "corpora", scratch / "guards", raw.parent, name)
    row = next(
        r.split()
        for r in (stage.HERE / "results-S/manifest.txt").read_text().splitlines()
        if r.startswith(name + " ")
    )
    assert [source.stat().st_size, raw.stat().st_size] == list(map(int, row[1:3]))
    return source, raw, row[3:]


def expectation(src, raw, width):
    """The task must have verified every returned byte and declared the selected route."""
    route = "eligible" if width >= 10 else "shaped"
    return f"{src.name} {width} {route} {raw.stat().st_size}\n"


def cell(scratch, name, layout, arm, width):
    """Each instrumented process contains one call and one verification."""
    folder = scratch / "out" / "retire" / f"{name}-{layout}-{arm}-{width}"
    folder.mkdir(parents=True, exist_ok=False)
    src, raw, _ = files(scratch, name)
    binary = local.driver(scratch, "bare", arm, layout)
    source = scratch / "build" / f"bare-{arm}" / "examples/handoff.rs"
    assert source.read_bytes() == (stage.HERE / "public.rs").read_bytes()
    (folder / "binary").write_text(inputs.digest(binary) + "\n")
    command = [
        "strace",
        "-f",
        "-q",
        "-s",
        "4096",
        "-e",
        "trace=" + CALLS,
        "-o",
        folder / "events",
        "--",
        binary,
        "valid",
        src,
        raw,
        str(width),
    ]
    print(folder.name, flush=True)
    output = folder / "verified"
    with output.open("x") as out, (folder / "error").open("x") as err:
        sp.run(command, stdout=out, stderr=err, check=True)
    assert output.read_text() == expectation(src, raw, width)
    assert not (folder / "error").read_bytes()


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("--layouts", choices=local.LAYOUTS, nargs="+", default=local.LAYOUTS)
    cli.add_argument("--arms", choices=ARMS, nargs="+", default=ARMS)
    cli.add_argument("--names", choices=[PREFIX, X4], nargs="+", default=[PREFIX, X4])
    cli.add_argument(
        "--widths", choices=[1, 8, 10, 20], type=int, nargs="+", default=[1, 8, 10, 20]
    )
    args = cli.parse_args()
    for (name, width), layout, arm in itertools.product(CASES, args.layouts, args.arms):
        if name in args.names and width in args.widths:
            cell(args.scratch.resolve(), name, layout, arm, width)
