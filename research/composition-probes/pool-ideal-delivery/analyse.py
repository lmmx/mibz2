"""Audit all arm identities and measurements before computing any paired contrasts."""

from __future__ import annotations

import argparse
import json
import math
import random
import re
import statistics
import sys
from pathlib import Path

import build
import study

sys.path.insert(0, str(build.ROOT / "frontier/tools"))
import model_pressure

PAIRS = (
    ("none", "real-default"),
    ("D", "paid-lend"),
    ("paid-lend", "real-default"),
    ("paid-whole", "real-default"),
    ("paid-stream", "real-default"),
    ("wake-read", "real-default"),
    ("wake-lend", "paid-lend"),
)


def require(ok: bool, why: str) -> None:
    if not ok:
        raise ValueError(why)


def finite(n: object) -> bool:
    return type(n) in (float, int) and math.isfinite(n)


def positive(n: object) -> bool:
    return finite(n) and n > 0


def nat(n: object) -> bool:
    return type(n) is int and n >= 0


def vector(row: dict, key: str, n: int) -> list[int]:
    v = row[key]
    require(type(v) is list and len(v) == n and all(map(nat, v)), f"invalid {key}")
    return v


def digest(s: str, size: int = 64) -> bool:
    return isinstance(s, str) and bool(re.fullmatch(f"[0-9a-f]{{{size}}}", s))


def same(left: object, right: object) -> bool:
    # Unlike Python equality this distinguishes e.g. 1, 1.0 and True.
    return json.dumps(left, sort_keys=True, allow_nan=False) == json.dumps(
        right, sort_keys=True, allow_nan=False
    )


def validate_plan(plan: dict, host: dict, cell: str) -> None:
    physical = cell == "i9"
    size, compressed, out, expected = study.INPUTS[cell]
    fixed = {
        "schema": 1,
        "label": cell,
        "design": study.DESIGN,
        "factors": list(study.FACTORS),
        "screen_arms": list(study.SCREEN),
        "arms": list(study.ARMS),
        "include_real_control": True,
        "requested_threads": study.THREADS[cell],
        "rounds": study.ROUNDS[cell],
        "settle_s": 0.0,
        "prespin_ms": 0,
        "seed": study.SEED,
        "placement": {"mode": "unpinned", "taskset_cpus": None, "scanner_cpu": None},
        "corpus_bytes": size,
        "corpus_sha256": compressed,
        "expected_bytes": out,
        "expected_output_sha256": expected,
        "blocks": study.BLOCKS[cell],
        "pins": build.PINS,
        "perf_scope": "timed-pass" if physical else None,
        "timeout_s": 180,
    }
    for key, value in fixed.items():
        require(same(plan[key], value), f"wrong {key}")
    git, built = plan["git"], plan["build"]
    require(digest(git["head"], 40), "missing commit")
    require(git["dirty"] is False or cell == "smoke", "dirty source tree")
    require(git["performance_fingerprint"] == build.PERFORMANCE, "wrong performance inputs")
    require(built["base"] == build.BASE, "wrong baseline")
    require(built["inputs"] == build.inputs(), "wrong diagnostic inputs")
    require(set(built["binaries"]) == set(build.VARIANTS), "incomplete binaries")
    hashes = list(built["binaries"].values()) + [built["dispatch"]]
    require(all(map(digest, hashes)) and len(set(hashes)) == len(hashes), "wrong build identities")
    require(host["require_i9"] is physical, "wrong host check")
    if physical:
        require("i9-10900K" in plan["host"]["cpu_model"], "wrong CPU")
        require(host["n_cores"] == 10 and host["n_cpus"] == 20, "wrong topology")
        require(host["cpus_allowed"] == list(range(20)), "restricted affinity")
        require(host["cpu_quota"]["state"] == "unlimited", "restricted or unknown quota")
        require(bool(host["perf_bin"]), "missing perf")


def validate_screen(row: dict, count: int) -> tuple:
    arm = row["arm"]
    require(nat(row["blocks"]) and row["blocks"] == count, "missing blocks")
    stores = vector(row, "stores", 5)
    kinds = vector(row, "distinct", 4)
    require(min(stores) > 0 and 0 < min(kinds) <= max(kinds) <= count, "invalid store")
    require(nat(row["emitted_bytes"]) and stores[-1] == row["emitted_bytes"], "emission size")
    record = vector(row, "record_routes", 4)
    walked = vector(row, "routes", 4)
    if count >= study.BLOCKS["vm"]:
        require(record[0] > 0, "the shipped tour was never reached")
    admitted = sum(record)
    require(0 < admitted <= count and record[-1] == 0, "missing recorded walks")
    require(walked == ([0, 0, 0, admitted] if "E" in arm else record), "walk drift")
    construction = vector(row, "record_c", 5)
    covered, refused = construction[0], construction[4]
    require(
        covered <= count and construction == [admitted + refused, 0, 0, admitted, refused],
        "wrong construction coverage",
    )
    target = [0, admitted, refused, 0, 0] if "C" in arm else construction
    require(vector(row, "construction", 5) == target, "wrong construction mode")
    for key, active in (("real_smr", False), ("replay_smr", True)):
        wanted = [count if (p in arm) == active else 0 for p in "SMR"]
        require(vector(row, key, 3) == wanted, f"wrong {key} for {arm}")
    locks = vector(row, "locks_scm", 3)
    require(all(n == 0 for n, p in zip(locks, "SCM", strict=True) if p in arm), "locking replay")
    ca, cr, walk, copy = vector(row, "phase_ns", 4)
    edges = row["edge_bytes"]
    charged = "C" in arm and "E" not in arm
    require(nat(edges) and (edges > 0) == charged and (copy > 0) == charged, "edge copy")
    require(walk > 0 and (ca > 0) == ("C" not in arm), "missing or unexpected phase")
    require((cr > 0) == ("C" not in arm and refused > 0), "refusal time")
    return tuple(stores + kinds + record + construction)


def perf_ratio(perf: dict) -> float:
    require(perf["scope"] == "timed-pass", "counters include untimed work")
    events = {}
    for label, data in perf["events"].items():
        label = label.split("/", 2)[1] if "/" in label else label
        key = label.strip().lower().split(":")[0]
        if key in {"cycles", "ref-cycles", "instructions", "llc-load-misses"}:
            require(key not in events and positive(data["value"]), "duplicate or invalid counter")
            pct = data["enabled_pct"]
            require(finite(pct) and 99.9 <= pct <= 100, "multiplexed or invalid counter")
            events[key] = data["value"]
    require(len(events) == 4, "missing counters")
    return events["cycles"] / events["ref-cycles"]


def validate_rows(cell: str, raw: list[dict], norm: list[dict]) -> tuple[dict, float | None]:
    rounds = study.ROUNDS[cell]
    threads = study.THREADS[cell]
    count = study.BLOCKS[cell]
    _, _, out, expected = study.INPUTS[cell]
    require(len(raw) == rounds * len(study.ARMS), "incomplete grid")
    identities, copies = set(), set()
    screen, by_arm = [], {a: [] for a in study.ARMS}
    for rnd in range(rounds):
        shuffled = list(study.ARMS)
        random.Random(study.SEED * 1000 + rnd).shuffle(shuffled)
        for order, arm in enumerate(shuffled):
            pos = len(shuffled) * rnd + order
            row = raw[pos]
            require(row["termination"] == "success", f"failed row {pos}")
            require(
                same([row[k] for k in ("round", "order", "position")], [rnd, order, pos]),
                "out of order",
            )
            require(row["arm"] == row["observed"] == arm, "arm drift")
            require(row["hash"] == expected and nat(row["out"]) and row["out"] == out, "output")
            require(
                nat(row["requested_threads"]) and row["requested_threads"] == threads, "threads"
            )
            workers = 0 if arm == "paid-whole" else threads if arm == "paid-stream" else threads - 1
            if cell == "i9" and arm == "paid-stream":
                workers = 8
            require(same([row["workers"], row["window"]], [workers, workers * 4]), "worker plan")
            lending = "D" in arm or arm.endswith("-lend")
            require(nat(row["loans"]) and row["loans"] == (count if lending else 0), "loans")
            require(positive(row["wall"]), "invalid wall")
            require(all(finite(row[k]) and row[k] >= 0 for k in ("user_s", "sys_s")), "invalid CPU")
            require(row["user_s"] + row["sys_s"] > 0, "missing CPU")
            require(nat(row["maxrss_kib"]) and row["maxrss_kib"] > 0, "missing peak RSS")
            if cell == "i9":
                perf_ratio(row["perf"])
            else:
                require(row["perf"] is None, "unexpected counters")
            if arm in study.SCREEN:
                identities.add(validate_screen(row, count))
                if row["edge_bytes"]:
                    copies.add(row["edge_bytes"])
                projected = {k: row[k] for k in ("round", "wall", "termination", "out", "hash")}
                projected["ideal"] = study.runner.arm_factors(arm, study.FACTORS)
                screen.append(projected)
            by_arm[arm].append(row)
    require(len(identities) == len(copies) == 1, "store, route or copy drift")
    require(same(norm, screen), "normalized screen differs from raw")
    spread = None
    if cell == "i9":
        clocks = [statistics.median(perf_ratio(r["perf"]) for r in arm) for arm in by_arm.values()]
        spread = max(clocks) / min(clocks)
        require(spread <= 1.05, "inter-arm clock spread above 5%")
    return by_arm, spread


def intervals(a: list[dict], b: list[dict]) -> dict:
    metrics = {
        "wall": lambda r: r["wall"],
        "cpu": lambda r: r["sys_s"] + r["user_s"],
        "peak_rss": lambda r: r["maxrss_kib"],
    }
    return {
        name: [
            math.exp(x)
            for x in model_pressure.interval(
                [math.log(f(x) / f(y)) for x, y in zip(a, b, strict=True)]
            )
        ]
        for name, f in metrics.items()
    }


def report(cell: str, raw: list[dict], norm: list[dict]) -> dict:
    data, spread = validate_rows(cell, raw, norm)
    result = {"cell": cell, "rows": len(raw), "scope": "diagnostic", "clock_spread": spread}
    if cell == "smoke":
        return result
    comparisons = {f"{a}/{b}": intervals(data[a], data[b]) for a, b in PAIRS}
    drift = comparisons["none/real-default"]["wall"][0]
    if cell == "i9":
        require(0.95 <= drift <= 1.05, "diagnostic control drift above 5%")
    paired = model_pressure.contrasts(norm, list(study.FACTORS), min_rounds=study.ROUNDS[cell])
    direct, pairs = model_pressure.opportunities(paired)
    if pairs:
        next_part = "".join(max(pairs, key=lambda p: pairs[p]["joint"][0]))
    elif direct:
        next_part = max(direct, key=lambda p: direct[p][0])
    else:
        next_part = None
    paid = [comparisons["wake-read/real-default"], comparisons["wake-lend/paid-lend"]]
    advance = (
        cell == "i9"
        and min(d["wall"][2] for d in paid) < 1
        and max(d["wall"][1] for d in paid) <= 1
        and max(d["peak_rss"][0] for d in paid) <= 1.05
    )
    arm_summary = {}
    for arm, rows in data.items():
        d = {
            "median_wall_s": statistics.median(r["wall"] for r in rows),
            "median_process_cpu_s": statistics.median(r["sys_s"] + r["user_s"] for r in rows),
            "median_peak_kib": statistics.median(r["maxrss_kib"] for r in rows),
        }
        if arm in study.SCREEN:
            d.update(
                median_worker_phase_ns=[
                    statistics.median(r["phase_ns"][i] for r in rows) for i in range(4)
                ],
                edge_copy_bytes=rows[0]["edge_bytes"],
                emission_copy_bytes=rows[0]["emitted_bytes"] if "E" in arm else 0,
                routes=rows[0]["routes"],
            )
        arm_summary[arm] = d
    result.update(
        scope="physical diagnostic" if cell == "i9" else "exploratory shared VM",
        ratios=comparisons,
        single_log_savings=paired["singles"],
        pair_log_contrasts={"".join(k): v for k, v in paired["pairs"].items()},
        direct=sorted(direct),
        complementary=sorted("".join(k) for k in pairs),
        prioritise=next_part,
        advance_wake_to_production_comparison=advance,
        arms=arm_summary,
    )
    return result


def score(out: Path, cell: str, expected_head: str | None = None) -> dict:
    def load(name):
        return json.loads((out / name).read_text())

    def rows(name):
        return [json.loads(line) for line in (out / name).read_text().splitlines()]

    require((out / "collected.txt").read_text() == "complete\n", "incomplete collection")
    plan = load("plan.json")
    validate_plan(plan, load("host.json"), cell)
    if cell == "i9" or expected_head is not None:
        require(expected_head == plan["git"]["head"], "supply the exact recorded attempt pin")
    summary = load("summary.json")
    expected = [study.ROUNDS[cell], len(study.ARMS) * study.ROUNDS[cell], 0]
    require(same([summary[k] for k in ("rounds", "total", "failed")], expected), "summary")
    if cell == "smoke":
        for name in ("control", "wake"):
            stress = load(f"stress-{name}.json")
            require(stress["rc"] == 0 and stress["timed_out"] is False, "failed stress")
            require(stress["stdout"].strip() == "checked 132 reader/error cases", "stress coverage")
    return report(cell, rows("raw_runs.jsonl"), rows("normalized_rows.jsonl"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cell", choices=study.ROUNDS)
    parser.add_argument("output", type=Path)
    parser.add_argument("--expect-head", help="exact attempt pin, required for i9 readback")
    args = parser.parse_args()
    print(
        json.dumps(
            score(args.output, args.cell, args.expect_head),
            indent=2,
            sort_keys=True,
            allow_nan=False,
        )
    )
