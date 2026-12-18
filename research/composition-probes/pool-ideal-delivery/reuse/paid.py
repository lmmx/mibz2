"""Run or independently audit the two paid VM pairs using the existing consumer."""

from __future__ import annotations

import argparse
import json
import random
import statistics
import time
from pathlib import Path
from tempfile import TemporaryDirectory

import stage
from stage import build

import analyse
import study
from analyse import digest, finite, positive, require, same

APIS = ("real-default", "paid-lend")
KINDS = ("control", "size")
SIZE, COMPRESSED, OUT, EXPECTED = study.INPUTS["vm"]


def order():
    """Yield the registered sequence of matched rounds, binaries and API calls."""
    for r in range(8):
        pairs = [(k, api) for k in KINDS for api in APIS]
        random.Random(study.SEED * 1000 + r).shuffle(pairs)
        for kind, api in pairs:
            yield r, kind, api


def inputs():
    """Record the fingerprints of this experiment in the paid plan."""
    return {
        p.name: build.sha(p) for p in sorted(stage.HERE.iterdir()) if p.suffix in (".py", ".patch")
    }


def collect(out: Path, path: Path, budget: int):
    """Check the stress cases, then preserve every child result before scoring."""
    out.mkdir(exist_ok=False, parents=True)
    build.TARGET = stage.TARGET
    build.validate_inputs()
    study.ideal_screen.check_baseline_env()
    study.ideal_screen.check_host(out, require_i9=False, require_perf=False)
    git = study.ideal_screen.check_checkout(
        require_clean=True, expected_fingerprint=build.PERFORMANCE
    )
    record = json.loads((stage.TARGET / "build.json").read_text())
    require(record == stage.identity(), "build drift")
    plan = {
        "build": record,
        "git": git,
        "inputs": inputs(),
        "compressed": COMPRESSED,
        "expected": EXPECTED,
        "order": list(order()),
        "budget": budget,
    }
    study.ideal_screen.save_json(out / "plan.json", plan)
    with TemporaryDirectory(dir=stage.TARGET) as temp, study.budget(time.monotonic() + budget):
        work = Path(temp)
        study.stress(work, out, variants=KINDS)
        source = study.corpus("vm", path, work)
        with (out / "raw.jsonl").open("x") as dest:
            for r, kind, api in order():
                binary = stage.BINS[kind]
                sha = build.sha(binary)
                require(sha == record["binaries"][kind], "changed binary")
                child = study.runner.run_child_wait4(
                    [str(binary), str(source), "3", api, EXPECTED],
                    env={"LC_ALL": "C"},
                    timeout=180,
                )
                row = {"round": r, "binary": sha, "variant": kind, "api": api, "child": child}
                print(json.dumps(row), file=dest, flush=True)
                require(not child["timed_out"] and child["rc"] == 0, "failed process")
        require(build.sha(source.with_name(EXPECTED + ".raw")) == EXPECTED, "reference drift")
        require(build.sha(source) == COMPRESSED and record == stage.identity(), "source drift")
        require(
            git
            == study.ideal_screen.check_checkout(
                require_clean=True, expected_fingerprint=build.PERFORMANCE
            ),
            "checkout drift",
        )
        (out / "collected.txt").write_text("complete\n")


def score(out: Path) -> dict:
    """Reject invalid cells before computing matched ratios or recommending a test."""
    require((out / "collected.txt").read_text() == "complete\n", "incomplete collection")
    plan = json.loads((out / "plan.json").read_text())
    record, git = plan["build"], plan["git"]
    require(same(plan["order"], list(order())), "wrong order")
    require(plan["compressed"] == COMPRESSED and plan["expected"] == EXPECTED, "wrong corpus")
    require(plan["inputs"] == inputs(), "probe drift")
    require(digest(git["head"], 40) and git["dirty"] is False, "dirty checkout")
    require(git["performance_fingerprint"] == build.PERFORMANCE, "baseline drift")
    require(record["base"] == build.BASE, "wrong production decoder")
    require(record["patch"] == build.sha(stage.HERE / "size.patch"), "wrong patch")
    require(record["driver"] == build.sha(stage.HERE.parent / "main.rs"), "wrong driver")
    bins = record["binaries"]
    require(set(bins) == set(KINDS), "wrong variants")
    require(all(map(digest, bins.values())) and len(set(bins.values())) == 2, "wrong binaries")
    for k in KINDS:
        tested = json.loads((out / f"stress-{k}.json").read_text())
        require(tested["timed_out"] is False and tested["rc"] == 0, "failed stress")
        require(tested["stdout"] == "checked 132 reader/error cases\n", "incomplete stress")
    groups = {(k, api): [] for k in KINDS for api in APIS}
    records = (out / "raw.jsonl").read_text().splitlines()
    for line, (r, kind, api) in zip(records, order(), strict=True):
        sample = json.loads(line)
        require(same([sample["round"], sample["variant"], sample["api"]], [r, kind, api]), "arm")
        require(sample["binary"] == bins[kind], "binary drift")
        child = sample["child"]
        require(child["timed_out"] is False and same(child["rc"], 0), "failed process")
        row = json.loads(child["stdout"])
        observed = {
            "observed": api,
            "requested_threads": 3,
            "workers": 2,
            "window": 8,
            "loans": 431 if api == "paid-lend" else 0,
            "out": OUT,
            "hash": EXPECTED,
            "termination": "success",
        }
        require(same({k: row[k] for k in observed}, observed), "output or dispatch")
        require(positive(row["wall"]) and positive(child["maxrss_kib"]), "wall or RSS")
        for k in ("sys_s", "user_s"):
            require(finite(child[k]) and child[k] >= 0, "invalid CPU")
        require(child["user_s"] + child["sys_s"] > 0, "missing CPU")
        groups[kind, api].append({**child, "wall": row["wall"]})
    results = {}
    for api in APIS:
        a, b = (groups[k, api] for k in ("size", "control"))
        ratios = analyse.intervals(a, b)
        ratios["median_rss_ratio"] = statistics.median(x["maxrss_kib"] for x in a) / (
            statistics.median(x["maxrss_kib"] for x in b)
        )
        results[api] = ratios
    recommend = any(v["wall"][2] < 1 for v in results.values()) and all(
        v["wall"][1] <= 1 and v["median_rss_ratio"] <= 1.05 for v in results.values()
    )
    return {"scope": "VM", "ratios": results, "recommend_comparison": recommend}


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("out", type=Path)
    cli.add_argument("--input", type=Path, help="collect with this x1 corpus, omit to rescore")
    cli.add_argument("--budget", type=int, default=1200)
    args = cli.parse_args()
    if args.input:
        collect(args.out, args.input, args.budget)
    print(json.dumps(score(args.out), indent=2))
