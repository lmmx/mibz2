#!/usr/bin/env python3
"""Exercise all diagnostic shapes with the existing event-clock binaries. No timing."""

import argparse
import json
from pathlib import Path
import subprocess as sp

import logical
from prepare import require, ROOT
import score

EXTRA = {
    "text": (52, 0, 55_563_809),
    "wikidata-x4": (1724, 928, 838_800_784),
    "wikidata-distinct": (3532, 2928, 2_671_200_000),
}


def record(root, arm, name):
    tree = root / "build" / f"logical-{arm}"
    data = root / "guards" if name == "text" else ROOT / "corpora"
    path = root / "out" / f"logical-{arm}-{name}"
    with path.open("x") as log:
        sp.run(
            [
                tree / "target/release/examples/handoff",
                data / f"{name}.bz2",
                root / "inputs" / f"{name}.raw",
            ],
            stdout=log,
            cwd=tree,
            check=True,
        )


def inspect(root, arm, name, facts):
    path = root / "out" / f"logical-{arm}-{name}"
    blocks, calls, size = facts
    lines = path.read_text().splitlines()
    for expected, line in zip(logical.WIDTHS, lines, strict=True):
        request, payload = line.split(" ", 1)
        require(int(request) == expected, (name, arm, request))
        d = json.loads(payload)
        workers = min(expected, 8 if name == "text" else 10)
        epochs = 1 + int(name == "text") + int(expected == 4)
        require(d["active"] == workers and d["wire_calls"] == calls, (name, arm, request))
        require(d["plans"] == blocks and d["bytes"] == size, (name, arm, request))
        # Match ab's six-place serialization solely to check its rounding tolerance.
        tick_equivalent = round(d["api_ns"] / 1e9, 6)
        score.ledger(d, name, expected, tick_equivalent, size)
        require(d["epochs"] > 1 or expected != 4, "missed forced growth")
        print(
            arm,
            name,
            expected,
            d["width"],
            workers,
            d["epochs"],
            epochs,
            "hit" if d["epochs"] == epochs else "miss",
            blocks,
            calls,
            size,
            "yes",
            flush=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scratch", type=Path)
    parser.add_argument("--record", action="store_true")
    parser.add_argument("--files", choices=list(EXTRA), nargs="+", default=list(EXTRA))
    args = parser.parse_args()
    root = args.scratch.resolve()
    print("Ordered events only. No durations or rates.")
    print("arm file request scan active epochs prior match blocks wires bytes closes")
    for name, spec in dict(wikidata=logical.FILES["wikidata"], **EXTRA).items():
        if name != "wikidata" and name not in args.files:
            continue
        for arm in logical.ARMS:
            if args.record and name != "wikidata":
                record(root, arm, name)
            inspect(root, arm, name, spec)


if __name__ == "__main__":
    main()
