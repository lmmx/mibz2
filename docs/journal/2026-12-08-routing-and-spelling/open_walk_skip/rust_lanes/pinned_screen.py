#!/usr/bin/env python3
"""Compare the fixed Rust builds under Callgrind. No timing mode."""

import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import sys

here = Path(__file__).resolve().parent
repo = here.parents[4]
driver = here.parents[1] / "endpoint_tie_replace" / "tie_driver.rs"
events = "Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw".split()
fold = "ea01be46014b9a05"
version = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
widths = (4, 8, 16)


def windows(folder):
    manifest = json.loads((repo / "bench/wikidata.json").read_text())
    files = []
    for info in manifest["windows"]:
        path = (folder / (info["name"] + ".bin")).resolve()
        assert hashlib.sha256(path.read_bytes()).hexdigest() == info["sha256"]
        files.append(path)
    assert len(files) == 12 and len(set(files)) == 12
    return files


def run(k, dest, files):
    # Out-of-tree scratch builds. The 4-lane baseline receives no patch.
    src = dest / f"build{k}"
    src.mkdir()
    for name in ("src", "examples", "benches", "tests"):
        shutil.copytree(repo / name, src / name)
    for name in ("rust-toolchain.toml", "Cargo.toml", "Cargo.lock", "README.md"):
        shutil.copyfile(repo / name, src / name)
    shutil.copyfile(driver, src / "examples/tie_driver.rs")
    if k != 4:
        sp.run(
            ["git", "apply", "--whitespace=nowarn", here / f"k{k}_macro.patch"], cwd=src, check=True
        )
    assert sp.check_output(["rustc", "-V"], cwd=src, text=True).strip() == version
    lanes = (src / "src/open/lanes.rs").read_text()
    assert "const ANCHORS: usize = 16;" in lanes
    assert f"const LANES: usize = {k};" in lanes
    sp.run(
        ["cargo", "build", "--locked", "--release", "--example", "tie_driver"],
        cwd=src,
        stdout=sys.stderr,
        check=True,
    )
    binary = src / "target/release/examples/tie_driver"
    for scope in ("walk", "total"):
        prefix = dest / f"{scope}{k}"
        args = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--D1=32768,8,64",
            "--LL=262144,4,64",
            "--callgrind-out-file=" + str(prefix) + ".cg",
        ]
        if scope == "walk":
            args.append("--toggle-collect=*Walk*run*")
        with prefix.with_suffix(".log").open("w") as out:
            sp.run([*args, binary, "1", *files], stdout=out, stderr=sp.STDOUT, check=True)


def read(dest, k, scope):
    prefix = dest / f"{scope}{k}"
    log = prefix.with_suffix(".log").read_text()
    assert f"blocks 431 bytes 209700196 fold {fold}" in log
    cg = prefix.with_suffix(".cg").read_text()
    assert "desc: LL cache: 262144 B, 64 B, 4-way associative" in cg
    assert "desc: D1 cache: 32768 B, 64 B, 8-way associative" in cg
    assert "events: " + " ".join(events) in cg
    if scope == "walk":
        seen = set(map(int, re.findall(r"Walk>::run::<(\d+)>", cg)))
        assert seen == set(range(1, k + 1)), seen
    vals = list(map(int, re.search(r"^totals: (.+)$", cg, re.M)[1].split()))
    assert len(vals) == len(events) and vals[0] > 0
    assert vals == list(map(int, re.search(r"Collected : (.+)", log)[1].split()))
    return dict(zip(events, vals))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("windows", type=Path)
    p.add_argument("out", type=Path, help="new scratch directory or raw Callgrind files")
    p.add_argument("--read", action="store_true", help="reduce existing profiles only")
    args = p.parse_args()
    files = windows(args.windows)
    dest = args.out.resolve()
    if not args.read:
        dest.mkdir()
        for name in ("FORCED", "CARGO_TARGET_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
            os.environ.pop(name, None)
        for k in widths:
            run(k, dest, files)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["scope", "k", "crc_fold", *events])
    for scope in ("walk", "total"):
        ir = {}
        for k in widths:
            row = read(dest, k, scope)
            ir[k] = row["Ir"]
            writer.writerow([scope, k, fold, *row.values()])
        print(scope, "8 vs 4", 100 * (ir[8] / ir[4] - 1), "%", file=sys.stderr)
        if scope == "walk":
            print("5% gate", "pass" if 100 * ir[8] <= 105 * ir[4] else "stop", file=sys.stderr)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    main()
