#!/usr/bin/env python3
"""Collect two fixed cache models on the original wiring bracket or enclosing direct call."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
from itertools import product
from pathlib import Path
import subprocess as sp
import sys

P = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(P))
import inputs
import local
from stage import ROOT

SIZES = {256: 4, 2048: 16}  # KiB, ways
ROLES = list(product(SIZES, local.COUNTED, local.LAYOUTS, local.ARMS))
TOGGLE = {"cache": "*handoff_wire*", "consumer": "*decode_direct_within"}


def folder(root, capacity, item, layout, arm, *, scope="cache"):
    """One observation for each original binary, geometry and file."""
    assert scope in TOGGLE
    return root / "out" / scope / f"{capacity}-{item}-{layout}-{arm}"


def assets(root, item, layout, arm):
    """Check binary, input and reference digests before running."""
    driver = local.driver(root, "prof", arm, layout)
    manifest = P / "results-S"
    profiles = (manifest / f"assembly-profile-{layout}.txt").read_text().splitlines()
    index = profiles.index(f"{arm} profile")
    ident = profiles[index + 1].split()
    assert ident[:2] == ["file", "handoff"] and inputs.digest(driver) == ident[2]
    data = inputs.compressed(Path("corpora"), root / "guards", root / "inputs", item)
    truth = root / "inputs" / f"{item}.raw"
    row = next(
        line.split()
        for line in (manifest / "manifest.txt").read_text().splitlines()
        if line.startswith(item + " ")
    )
    assert row[1:] == [
        str(data.stat().st_size),
        str(truth.stat().st_size),
        inputs.digest(data),
        inputs.digest(truth),
    ]
    return driver, data, truth, ident[2], row[4]


def command(driver, data, size, dest, capacity, debug, *, scope="cache"):
    """Leave instrumentation on throughout. Toggle only event aggregation."""
    vg = ["valgrind"]
    if debug is not None:
        vg.append(f"--extra-debuginfo-path={debug}")
    return [
        *vg,
        "--tool=callgrind",
        "--branch-sim=yes",
        "--cache-sim=yes",
        "--simulate-wb=yes",
        "--simulate-hwpref=no",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        f"--LL={capacity * 1024},{SIZES[capacity]},64",
        "--collect-atstart=no",
        f"--toggle-collect={TOGGLE[scope]}",
        f"--callgrind-out-file={dest / 'ir'}",
        f"--log-file={dest / 'trace'}",
        "--error-exitcode=77",
        driver,
        data,
        str(size),
    ]


def observe(root, cell, debug, *, scope="cache"):
    """Require byte equality in addition to a full-output digest."""
    capacity, item, layout, arm = cell
    dest = folder(root, *cell, scope=scope)
    driver, data, truth, exe, expected = assets(root, item, layout, arm)
    dest.mkdir(parents=True, exist_ok=False)
    print("begin", dest.name, flush=True)
    size = truth.stat().st_size
    cmd = command(driver, data, size, dest, capacity, debug, scope=scope)
    total = mismatch = 0
    h = hashlib.sha256()
    with truth.open("rb") as ref, sp.Popen(cmd, stdout=sp.PIPE) as child:
        while buf := child.stdout.read(1048576):
            h.update(buf)
            total += len(buf)
            mismatch += int(ref.read(len(buf)) != buf)
        assert child.wait() == 0 and total == size and mismatch == 0 and not ref.read(1)
    assert h.hexdigest() == expected
    with (dest / "checked").open("x") as f:
        print(dest.name, exe, total, expected, mismatch, file=f)
    print("verified", dest.name, flush=True)


if __name__ == "__main__":
    assert __debug__ and Path.cwd() == ROOT
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("--debug", type=Path)
    cli.add_argument("--jobs", type=int, default=2)
    cli.add_argument("--scope", choices=TOGGLE, default="cache")
    options = cli.parse_args()
    assert sp.check_output(["valgrind", "--version"], text=True).strip() == "valgrind-3.24.0"
    root = options.scratch.resolve()
    assert not any(folder(root, *cell, scope=options.scope).exists() for cell in ROLES)
    with ThreadPoolExecutor(max_workers=options.jobs) as pool:
        list(pool.map(lambda cell: observe(root, cell, options.debug, scope=options.scope), ROLES))
