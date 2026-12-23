"""Charge the new record consumers only where their state and admission permit it."""
import argparse
import json
from pathlib import Path
from statistics import median

import oracle
import record_walks as walks
import screen


def choices(block):
    if block.route != "open-fused":
        return ("RBS",)
    # Each maximal thick run consumes at least one record. Splitting
    # the marked run can add one thick strip. All Open originals in
    # this grid are narrow even using this conservative bound.
    assert 3 * (block.r - block.thin + 1) + 3 <= 65536
    assert 64 * block.r >= block.n
    return ("RBS", "base", "AS") + (("nt_cells",) if 10 * block.r < block.n else ())


def verify(directory):
    def read(name):
        return json.loads((directory / name).read_bytes())

    original = oracle.census(screen.HERE / "screen/default.tsv")
    walks.configure()
    assert read("sources.json") == walks.sources()
    inputs = read("inputs.json")
    assert inputs["cpu"] == 1
    expected = json.loads((screen.HERE / "screen/inputs.json").read_bytes())
    assert inputs["reference"]["wikidata"] == expected["reference"]["wikidata"]
    builds, code = read("builds.json"), read("codegen.json")
    output = {}
    for layout in screen.BUILDS:
        for arm in ["census", *walks.ARMS]:
            key = layout + "/" + arm
            flags = {"base": "", "AS": "AS"}.get(arm, "RBS")
            features = walks.COMMON + (["memory-lever"] if arm == "nt_cells" else [])
            features += [screen.FLAGS[f] for f in flags] + (["trace"] if arm == "census" else [])
            assert builds[key]["features"] == features and code[key]["flags"] == sorted("M" + flags)
            assert builds[key]["compiler"] == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
            assert code[key]["details"]["avx512_regs"] == 0
            if arm in walks.NEW:
                names = ("redesign::join_u128_long", "redesign::dict_code_rule_long") if arm == "AS" else (
                    "induce_cells_staged", "cells::send_rules")
                assert all(len(code[key]["extra"][k]) == 64 for k in names)
        data, cost = oracle.load(directory, layout)
        assert len(data) == 431 and all(original[b.file, b.id] == b for b in data)
        output[layout] = (data, cost["wikidata"]["branch_ns"])
    return output


def prices(data, charge, held):
    blocks = {b: samples for b, samples in data.items() if held is None or b.held == held}
    n = len(blocks)
    tax = n * charge
    star = sum(median(row["RBS"]) for row in blocks.values())
    star_splits = sum(sum(median(row["RBS"][k::2]) for k in (0, 1)) / 2 for row in blocks.values())
    base = sum(median(row["base"]) for row in blocks.values())
    oracle_rows = [oracle.route_costs(row, choices(b)) for b, row in blocks.items()]
    outcome = {}
    for arm in walks.NEW:
        values = [row[arm if arm in choices(b) else "RBS"] for b, row in blocks.items()]
        price = sum(map(median, values)) + tax
        wins = sum(tax + sum(v[i] for v in values) < sum(row["RBS"][i] for row in blocks.values())
                   for i in range(screen.ROUNDS))
        outcome[arm] = dict(eligible=sum(arm in choices(b) for b in blocks),
                            ratio=price / star, ms=price / 1e6, wins=wins)
    return dict(blocks=n, base_ms=base / 1e6, star_ms=star / 1e6,
                optimistic_net_pct=100 * (1 - (tax + sum(v for v, _ in oracle_rows)) / star),
                cross_net_pct=100 * (1 - (tax + sum(v for _, v in oracle_rows)) / star_splits),
                omission_over_star=1 + tax / star, charge_ns=tax, variants=outcome)


def evaluate(directory):
    both = verify(directory)
    train = {layout: prices(*dataset, False) for layout, dataset in both.items()}
    eligible = []
    for arm in walks.NEW:
        rows = [v["variants"][arm] for v in train.values()]
        if all(r["eligible"] >= 10 and r["ratio"] <= .98 and r["wins"] >= 6 for r in rows):
            eligible.append((max(r["ratio"] for r in rows), arm))
    nomination = min(eligible)[1] if eligible else None
    held = {layout: prices(*dataset, True) for layout, dataset in both.items()}
    all_rows = {layout: prices(*dataset, None) for layout, dataset in both.items()}
    return dict(training=train, nomination=nomination, held=held, all=all_rows)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("directory", type=Path)
    args = ap.parse_args()
    print(json.dumps(evaluate(args.directory), indent=2))
