"""Rebuild all three exact worker arms from a frozen revision and price the rule."""
from __future__ import annotations

import argparse
import concurrent.futures
import csv
import json
from pathlib import Path
import re
import shutil
from statistics import median

import codegen
import oracle
import screen

ROUTE = "RBSD"
TRAIN = screen.HERE / "screen"


def configure(pin):
    assert re.fullmatch("[a-f0-9]{40}", pin)
    screen.PIN = pin
    screen.FLAGS["D"] = "post-mtf-dispatch"
    screen.ARMS = ["base", "RBS", ROUTE]
    if ROUTE not in screen.OPEN:
        screen.OPEN.append(ROUTE)


def measure_all(work, directory, cpu):
    jobs = [(work, layout, arm) for layout in screen.BUILDS
            for arm in ["census", *screen.ARMS]]
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        fs = [pool.submit(screen.build, *job) for job in jobs]
        for f in fs:
            f.result()
    checks = {}
    for _, layout, arm in jobs:
        home = work / layout / arm
        check = codegen.audit(home, layout, arm)
        dis = codegen.asm_check.disasm(home / "block_screen")
        for name in ("dispatch::try_sparse", "dispatch::Routing>::refused"):
            found, _ = codegen.asm_check.extract_fn(dis, name)
            assert found == (arm == ROUTE), (name, layout, arm)
        checks[layout + "/" + arm] = dict(**check, paid_consumer=arm == ROUTE)
    (work / "codegen.json").write_text(json.dumps(checks, indent=2) + "\n")
    screen.measure(work, list(screen.BUILDS), screen.ARMS, cpu, directory)
    shutil.copy2(work / "codegen.json", directory / "codegen.json")


def family(b):
    if b.n < 4096 or not b.r or b.route != "segmented":
        return "stock"
    return "sparse" if 64 * b.r < b.n else "dense"


def fit(original, omitted):
    # Only original training observations. Fixed incumbent and independent
    # growth calibration are given in every fold.
    with (screen.HERE / "sparse-train.tsv").open() as f:
        covered = {(r["file"], int(r["id"])) for r in csv.DictReader(f, delimiter="\t")
                   if r["eligible"] == "true" and r["file"] != omitted}
    sums = [0.0, 0.0]
    sparse = False
    sources = {"sparse": set(), "dense": set()}
    for data, cost in original.values():
        part = {b: arms for b, arms in data.items() if not b.held and b.file != omitted}
        sparse_part = {b: arms for b, arms in part.items() if family(b) == "sparse"}
        if sparse_part:
            sources["sparse"].update(b.file for b in sparse_part)
            sparse |= bool(covered) and oracle.ceiling(sparse_part, cost)["split_net_pct"] >= 1
        for b, arms in part.items():
            if family(b) == "dense":
                sources["dense"].add(b.file)
                sums[0] += median(arms["RBS"])
                sums[1] += median(arms["staged"]) + cost[b.file]["branch_ns"]
    return dict(sparse=sparse, dense=bool(sums[0]) and sums[1] <= .99 * sums[0],
                sources={k: sorted(v) for k, v in sources.items()})


def compare(data, cost, config=None):
    sums = {a: 0.0 for a in screen.ARMS}
    for b, arms in data.items():
        for arm in screen.ARMS:
            if arm == ROUTE and config and config.get(family(b)) is False:
                sums[arm] += median(arms["RBS"]) + cost[b.file]["branch_ns"]
            else:
                # The actual branch, admission, failed attempts and hint are
                # inside RBSD. No double-charging the dispatch microbenchmark.
                sums[arm] += median(arms[arm])
    return dict(blocks=len(data), ms={k: v / 1e6 for k, v in sums.items()},
                route_over_base=sums[ROUTE] / sums["base"], route_over_star=sums[ROUTE] / sums["RBS"])


def score(directory, pin):
    original = {l: oracle.load(TRAIN, l) for l in screen.BUILDS}
    config = fit(original, None)
    assert config["sparse"] and config["dense"]
    loco = {file: fit(original, file) for file in screen.FILES}
    configure(pin)
    report = dict(pin=pin, fit=config, leave_out=loco, result={})
    for layout in screen.BUILDS:
        data, cost = oracle.load(directory, layout)
        assert set(data) == set(original[layout][0])
        rows = {}
        for file in screen.FILES:
            group = {b: arms for b, arms in data.items() if b.file == file}
            part = {}
            for held in (False, True):
                blocks = {b: arms for b, arms in group.items() if b.held == held}
                if blocks:
                    part["held" if held else "train"] = compare(blocks, cost)
            rows[file] = dict(**part, all=compare(group, cost), loco=compare(group, cost, loco[file]))
        report["result"][layout] = rows
    return report


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=["measure", "score"])
    p.add_argument("pin")
    p.add_argument("directory", type=Path)
    p.add_argument("--work", type=Path)
    p.add_argument("--cpu", type=int, default=1)
    args = p.parse_args()
    if args.action == "measure":
        configure(args.pin)
        measure_all(args.work.resolve(), args.directory, args.cpu)
    else:
        print(json.dumps(score(args.directory, args.pin), indent=2))
