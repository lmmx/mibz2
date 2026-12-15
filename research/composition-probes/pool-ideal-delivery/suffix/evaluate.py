"""Reuse the two-arm collector with a separate overlay and output directory."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
HARNESS = HERE.parent / "reuse"
sys.path.insert(0, str(HARNESS))

import paid
import stage
from stage import build

SHARED = {
    "paid.py": "9f511f1e3f40e13a9f679b499659986899515702be532bea2d7e8d620ecd9150",
    "stage.py": "adae590c26d03fff1d4ee4886be2af0c4fdb8080ee19421068b3bf97b178a3aa",
}


def configure():
    """Select private control and suffix builds, with the original paired protocol."""
    for source, digest in SHARED.items():
        if build.sha(HARNESS / source) != digest:
            raise ValueError(f"paired harness changed: {source}")
    stage.HERE = HERE
    stage.TARGET = build.ROOT / "target/pool-suffix"
    stage.BINS = {kind: stage.TARGET / kind / "target/release/pool-study" for kind in paid.KINDS}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--build", action="store_true")
    parser.add_argument("--input", type=Path)
    parser.add_argument("--budget", type=int, default=1200)
    parser.add_argument("out", type=Path, nargs="?")
    args = parser.parse_args()
    configure()
    if args.build:
        stage.stage()
    if args.out:
        if args.input:
            paid.collect(args.out, args.input, args.budget)
        print(json.dumps(paid.score(args.out), indent=2))
    elif args.input or not args.build:
        parser.error("choose --build or give an output directory")
