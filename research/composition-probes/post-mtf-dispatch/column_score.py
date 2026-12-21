"""Recompute the additional column-only lower bound and nomination rule."""
import argparse
import csv
import gzip
import json
from pathlib import Path
from statistics import median

import columns
import oracle
import screen

ELIGIBLE = columns.ARMS[1:]  # M-only and RBSM both use the same LF walk


def load(directory, layout, reference):
    def read(name):
        return json.loads((directory / name).read_text())

    info = read("inputs.json")
    assert info["files"] == {k: sha for k, (_, sha) in screen.FILES.items()}
    assert info["rounds"] == screen.ROUNDS and info["arms"] == columns.ARMS
    assert info["seed"] == screen.SEED and info["parent"] == screen.PIN
    assert info["layouts"] == list(screen.BUILDS)
    assert read("sources.json") == columns.sources()
    builds, code = read("builds.json"), read("codegen.json")
    for arm in ["census", *columns.ARMS]:
        name = layout + "/" + arm
        a, b = builds[name], code[name]
        assert a["parent"] == screen.PIN and a["exe"] == b["exe"]
        assert a["rustflags"] == screen.BUILDS[layout]
        assert a["probe"] == screen.sha(screen.HERE / "probe.rs")
        assert a["screen"] == screen.sha(screen.HERE / "screen.py")
        assert set(b["flags"]) == ({"M"} if arm == "base" else set("RBSM"))
        if arm in columns.NEW:
            assert b["column"] == arm and len(b["column_invert_sha256"]) == 64
    with (directory / f"{layout}.tsv").open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    blocks = {}
    for r in rows:
        k = (r["file"], int(r["id"]))
        assert k not in blocks
        b = reference[k]
        assert b.route == r["route"] == "column" and b.r == 0 and b.n >= 65536
        assert (b.bit, b.group, b.n, b.syms, b.alpha, b.r, b.size, b.thin) == tuple(
            int(r[i]) for i in ("bit", "group", "n", "syms", "alpha", "r", "bytes", "thin"))
        blocks[k] = b
    assert set(blocks) == {k for k in reference if k[0] in columns.FILES}
    data = {b: {a: [] for a in columns.ARMS} for b in blocks.values()}
    order = list(screen.order(columns.ARMS))
    with gzip.open(directory / f"{layout}-raw.tsv.gz", "rt") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            b = blocks[row["file"], int(row["id"])]
            slot, rnd = int(row["slot"]), int(row["round"])
            arm = row["arm"]
            assert b.bit == int(row["bit"]) and 0 <= slot < len(columns.ARMS)
            assert len(data[b][arm]) == rnd and order[rnd][slot] == arm
            assert int(row["ns"]) > 0
            data[b][arm].append(int(row["ns"]))
    assert all(len(v) == screen.ROUNDS for arms in data.values() for v in arms.values())
    return data, oracle.costs(directory / f"{layout}-cost.tsv")


def prices(dataset, choose):
    blocks, cost = dataset
    group = {b: arms for b, arms in blocks.items() if choose(b)}
    assert group
    tax = sum(cost[b.file]["branch_ns"] for b in group)
    star = sum(median(arms["RBS"]) for arms in group.values())
    cross_star = sum((median(arms["RBS"][::2]) + median(arms["RBS"][1::2])) / 2
                     for arms in group.values())
    ceiling = [oracle.route_costs(a, ELIGIBLE) for a in group.values()]
    outcomes = {}
    for a in columns.ARMS:
        charge = 0 if a in ("base", "RBS") else tax
        total = sum(median(arms[a]) for arms in group.values()) + charge
        wins = sum(charge + sum(arms[a][i] for arms in group.values()) <
                   sum(arms["RBS"][i] for arms in group.values()) for i in range(screen.ROUNDS))
        outcomes[a] = dict(ms=total / 1e6, ratio=total / star, wins=wins)
    return dict(blocks=len(group), tax_ns=tax, arms=outcomes,
                optimistic_net_pct=100 * (1 - (sum(z[0] for z in ceiling) + tax) / star),
                cross_net_pct=100 * (1 - (sum(z[1] for z in ceiling) + tax) / cross_star))


def summary(data, names, held):
    def select(b):
        return b.file in names and (held is None or b.held == held)
    return {layout: prices(grid, select) for layout, grid in data.items()}


def fit(data, names):
    train = summary(data, names, False)
    files = [summary(data, {name}, False) for name in sorted(names)]
    nominees = []
    for arm in ELIGIBLE[1:]:
        rows = [layout["arms"][arm] for layout in train.values()]
        if (all(row["ratio"] <= .98 and row["wins"] >= 6 for row in rows)
                and all(rec["arms"][arm]["ratio"] <= 1.015 for f in files for rec in f.values())):
            nominees.append((max(r["ratio"] for r in rows), arm))
    return min(nominees)[1] if nominees else None


def evaluate(directory):
    reference = oracle.census(screen.HERE / "screen/default.tsv")
    columns.configure()
    data = {layout: load(directory, layout, reference) for layout in screen.BUILDS}
    names = set(columns.FILES)
    nominated = fit(data, names)
    leave_one_out = {n: fit(data, names - {n}) for n in sorted(names)}
    result = dict(nomination=nominated, leave_out=leave_one_out)
    for split, held in (("train", False), ("held", True), ("all", None)):
        result[split] = {n: summary(data, {n}, held) for n in sorted(names)}
        result[split]["both"] = summary(data, names, held)
    return result


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("directory", type=Path)
    args = ap.parse_args()
    print(json.dumps(evaluate(args.directory), indent=2))
