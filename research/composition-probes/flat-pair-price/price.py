"""Price all registered rows against the intact #3812 worker. CPU deltas x4."""
from collections import Counter
import csv
import json
import math
from pathlib import Path
from statistics import median
import sys

import bench
import forecast as f
from forecast import ARMS, MODE, ROUNDS, START, TERMS, plan

RESULTS = f.HERE / "results"
ORDER = (0, 1, 10, 2, 9, 3, 8, 4, 7, 5, 6)
LOCK = "a40ffcd0e235d15fd00877bc611dba030c83aee8"
KERNEL = "84b78bba59d138c88dd096cbba8417b9b36455ed"
PRIOR = "247224c9d2b88ba635220b1be2a70ec64d4458cc"
check = bench.REQUIRE


def rounds(path):
    with path.open() as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    check(len(rows) == ROUNDS * len(ARMS), "incomplete run")
    values = {a: [] for a in ARMS}
    transitions, positions = Counter(), Counter()
    for i, row in enumerate(rows):
        r, slot = divmod(i, len(ARMS))
        check((int(row["round"]), int(row["slot"])) == (r, slot), "missing pair")
        col = slot if r < len(ARMS) else -1-slot
        arm = ARMS[(r + ORDER[col]) % len(ARMS)]
        check(arm == row["arm"], "arm order")
        check(int(row["start"]) == r * START % 233, "block start")
        check((row["blocks"], row["steps"], row["bands"]) == ("233", "2668970", "827858"),
              "different population")
        ns = int(row["ns"])
        check(ns > 0, "nonpositive time")
        values[arm].append(ns)
        positions[arm, slot] += 1
        if slot:
            transitions[rows[i-1]["arm"], arm] += 1
    check(len(positions) == 121 and set(positions.values()) == {2}, "unbalanced positions")
    check(len(transitions) == 110 and set(transitions.values()) == {2}, "unbalanced carryover")
    return values


def ratios(values, arm, ref):
    return [x/y for x, y in zip(values[arm], values[ref], strict=True)]


def span_change(build, ratio):
    return {s: amount*(ratio-1) for s, amount in build["stage_proxy_cpu_ms_x4"].items()}


def transport(p, change, parent):
    # Apply a single delta to the relevant intercept. plan.py prices
    # signed changes and groups the three timed components into induction.
    stages = p.predict(plan.IdeaSpec(), MODE)["stages"]
    overrides = {}
    for name, delta in change.items():
        if delta:
            s = stages[name]
            ns = s["base_ns"] * (1 + delta / s["base_ms"])
            check(math.isfinite(ns) and ns >= 0, (name, ns))
            overrides[name] = ns
    pred = p.predict(plan.IdeaSpec(price_abs_ns=overrides, composition_overlap=True), MODE)
    penalty = pred["predicted"]["overlap_penalty_ms"]
    delta = pred["delta"]["wall_ms"]
    return {"wall_ms": parent + delta, "delta_ms": delta, "overlap_ms": penalty}


def map_build(p, build, values):
    parent = build["parent_ms"]
    scale = build["scale"]
    generic = p.predict(plan.IdeaSpec(), MODE)["stages"]
    raw_span = sum(generic[s]["base_ms"] for s in TERMS)
    trial = transport(p, span_change(build, build["max_gate_ratio"]), parent)
    check(abs(trial["wall_ms"] - build["gate_ms"]) < 1e-6, "wrong margin or overlap")
    rows = {}
    for arm, times in values.items():
        rel = ratios(values, arm, "ship")
        ratio = median(rel)
        change = span_change(build, ratio)
        mapped = transport(p, change, parent)
        check(mapped["overlap_ms"] == 0, "one induction group")
        check(abs(mapped["delta_ms"] - sum(change.values()) * scale) < 1e-6, "price applied twice")
        ref = ("flat" if arm.startswith("P") else "D1_bm8"
               if arm.startswith(("H", "N")) else "ship")
        local_delta = median(a-b for a, b in zip(times, values["ship"])) * 4e-6
        matched = median(ratios(values, arm, ref))
        rows[arm] = {
            "median_local_ms_x1": median(times)/1e6,
            "median_ns_per_step_inclusive": median(times)/2668970,
            "paired_ratio": ratio, "wins": sum(r < 1 for r in rel),
            "min_max": [min(rel), max(rel)],
            "order_stats_6_17": [sorted(rel)[5], sorted(rel)[16]],
            "matched_control": ref, "matched_ratio": matched,
            "matched_only_ms": transport(p, span_change(build, matched), parent)["wall_ms"],
            "prior_ms": build["arms"][arm]["wall_ms"],
            **mapped,
            "historical_flatq_ms": build["flatq_history_ms"] + mapped["delta_ms"],
            "gate": mapped["wall_ms"] <= build["gate_ms"],
            "generic_span_ms": parent + raw_span * scale * (ratio-1),
            "raw_local_cpu_delta_ms_x4": local_delta,
            "raw_delta_wall_ms": parent + scale*local_delta,
        }
    return {"parent_ms": parent, "gate_ms": build["gate_ms"], "flatq_ms": build["flatq_history_ms"],
            "generic_cpu_span_ms_x4": raw_span, "proxy_cpu_span_ms_x4": build["span_cpu_ms_x4"],
            "rank": sorted(ARMS, key=lambda a: rows[a]["wall_ms"]), "arms": rows}


def load(folder=RESULTS):
    spec = json.loads((f.HERE / "forecast.json").read_text())
    check(f.forecast() == spec, "frozen price context changed")
    lock = json.loads((folder / "lock.json").read_text())
    check(lock["forecast_sha256"] == bench.digest(f.HERE / "forecast.json"), "forecast pin")
    check(lock["input_sha256"] == spec["corpus_sha256"] and lock["cpu"] == f.CPU, "corpus or affinity")
    bench.profile((folder / "verified.tsv").read_text())
    doc = {"forecast": PRIOR, "kernel": KERNEL, "lock": LOCK, "ship": f.SHIP,
           "hill": f.HILL, "history": f.A1, "rounds": ROUNDS, "primary": spec["primary"]}
    for build in bench.BUILDS:
        listing = (folder / f"{build}.asm.txt").read_text()
        check("ELF SHA256 " + lock["artifacts"][build] in listing and
              "PASS. 11 distinct arms. 27 linked functions" in listing, "missing machine-code audit")
        times = rounds(folder / f"{build}.tsv")
        doc[build] = map_build(plan.CostPlanner(build), spec[build], times)
    return doc


def comparisons(folder):
    # Every comparator paired directly, never divide two marginal medians.
    yield "build\tarm\tvs\tmedian_ratio\twins\tlocal_delta_ms_x1"
    for build in bench.BUILDS:
        data = rounds(folder / f"{build}.tsv")
        for arm in ARMS:
            for ref in ARMS[:5]:
                if arm == ref:
                    continue
                rel = ratios(data, arm, ref)
                delta = median(a-b for a, b in zip(data[arm], data[ref])) / 1e6
                yield (f"{build}\t{arm}\t{ref}\t{median(rel):.8f}\t"
                       f"{sum(r < 1 for r in rel)}\t{delta:.7f}")


if __name__ == "__main__":
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else RESULTS
    result = load(folder)
    print(json.dumps(result, indent=2))
    (folder / "comparisons.tsv").write_text("\n".join(comparisons(folder)) + "\n")
