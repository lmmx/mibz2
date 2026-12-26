#!/usr/bin/env python3
"""Replay the VM's topology discrepancy, then the full suite at consistent affinity."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess as sp

from local import LAYOUTS, ARMS, rust
from stage import ROOT

POLICY = "parallel::plan_tests::the_policy_here"
WIKI = "parallel::plan_tests::wikidata_x4_programs_accepted"


def check(root, arm, layout, n):
    cwd = root / "build" / f"bare-{arm}"
    key = f"{layout}-{arm}"
    env = rust(layout)
    env["MIBZ2_X4_CORPUS"] = str(ROOT / "corpora" / "wikidata-x4.bz2")
    cargo = [
        "cargo",
        "test",
        "--offline",
        "--locked",
        "--release",
        "-j",
        "1",
        "--lib",
        "--no-run",
        "--target-dir",
        f"target-{layout}",
        "--message-format=json",
    ]
    text = sp.check_output(cargo, text=True, cwd=cwd, env=env)
    bins = [
        r["executable"]
        for r in map(json.loads, text.splitlines())
        if r.get("reason") == "compiler-artifact" and r.get("executable") and r["profile"]["test"]
    ]
    (exe,) = bins
    here = sorted(os.sched_getaffinity(0))
    if len(here) < n or n < 1:
        raise ValueError((here, n))
    selected = ",".join(map(str, here[:n]))
    run = ["taskset", "-c", selected, exe]
    out = root / "out"
    probe = sp.run(
        [exe, "--exact", POLICY, "--nocapture"],
        cwd=cwd,
        env=env,
        stdout=sp.PIPE,
        stderr=sp.STDOUT,
        text=True,
    )
    (out / f"policy-native-{key}").write_text(probe.stdout)
    if probe.returncode:
        diag = re.search(r"(\d+) cores of (\d+) CPUs", probe.stdout)
        if not diag or int(diag[1]) <= int(diag[2]):
            raise RuntimeError(probe.stdout)
        print(key, "native", diag[0], flush=True)
    else:
        print(key, "native policy passed", flush=True)
    for part, args in [
        ("consistent", ["--test-threads=1"]),
        ("programs", ["--ignored", "--exact", WIKI, "--test-threads=1"]),
    ]:
        with (out / f"{part}-{key}").open("x") as f:
            sp.run(run + args, cwd=cwd, env=env, stdout=f, stderr=sp.STDOUT, check=True)
        print(key, selected, part, "passed", flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("--cpus", type=int, default=4)
    p.add_argument("--arms", choices=ARMS, nargs="+", default=ARMS)
    p.add_argument("--layouts", choices=LAYOUTS, nargs="+", default=LAYOUTS)
    a = p.parse_args()
    for b in a.layouts:
        for arm in a.arms:
            check(a.root.resolve(), arm, b, a.cpus)
