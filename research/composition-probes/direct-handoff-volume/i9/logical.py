#!/usr/bin/env python3
"""Check actual job coverage and byte equality with an event clock. No time measurement."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess as sp
from prepare import HERE, ROOT, require, rust
import meter_stage
import score
import stage

FILES = {"wikidata": (431, 232, 209700196), "held-256": (256, 193, 186300000)}
ARMS = ["base", "s"]
WIDTHS = [1, 8, 10, 20, 4]


def run(root, arm):
    tree = root / "build" / f"logical-{arm}"
    stage.stage(tree, arm, "bare", stage.BASE)
    meter_stage.ledger(tree, logical=True)
    shutil.copyfile(HERE / "check.rs", tree / "examples" / "handoff.rs")
    sp.run(
        [
            "cargo",
            "build",
            "--offline",
            "--locked",
            "--release",
            "--example",
            "handoff",
            "-j",
            "1",
            "--target-dir",
            "target",
        ],
        cwd=tree,
        env=rust("default"),
        check=True,
    )
    for name in FILES:
        data = ROOT / "corpora" if name == "wikidata" else root / "inputs"
        with (root / "out" / f"logical-{arm}-{name}").open("x") as f:
            sp.run(
                [
                    tree / "target/release/examples/handoff",
                    data / f"{name}.bz2",
                    root / "inputs" / f"{name}.raw",
                ],
                cwd=tree,
                check=True,
                stdout=f,
            )


def read(root, arms):
    print("Logical clock. No elapsed times. All bytes matched.")
    print(
        "arm file requested scan_width workers epochs plans finishes wirings bytes capacity_closes"
    )
    for arm in arms:
        for name, (blocks, wires, n) in FILES.items():
            path = root / "out" / f"logical-{arm}-{name}"
            for width, line in zip(WIDTHS, path.read_text().splitlines(), strict=True):
                request, raw = line.split(" ", 1)
                d = json.loads(raw)
                require(int(request) == width and d["active"] == d["width"] == min(10, width), line)
                require(
                    d["blocks"] == d["plans"] == d["finishes"] == blocks and d["bytes"] == n, line
                )
                require(d["epochs"] == (2 if width == 4 else 1), line)
                require(d["wire_calls"] == wires and d["wire"] <= d["plan"], line)
                require(
                    sum(d[k] for k in score.CAPACITY) == d["capacity"] == d["width"] * d["api_ns"],
                    line,
                )
                require(d["gap"] + d["plan"] + d["finish"] == d["capacity"], line)
                require(0 <= d["changed_bytes"] <= (0 if width == 1 else n), line)
                print(
                    arm,
                    name,
                    width,
                    *(
                        d[k]
                        for k in (
                            "width",
                            "active",
                            "epochs",
                            "plans",
                            "finishes",
                            "wire_calls",
                            "bytes",
                        )
                    ),
                    "yes",
                )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("--build-and-run", action="store_true")
    p.add_argument("--arms", nargs="+", choices=ARMS, default=ARMS)
    args = p.parse_args()
    if args.build_and_run:
        for arm in args.arms:
            run(args.root.resolve(), arm)
    read(args.root, args.arms)
