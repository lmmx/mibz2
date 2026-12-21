"""Validate inputs, paid feature mappings and the decision logic off the critical path."""
from __future__ import annotations

import argparse
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess

import build
from build import require
import score
from score import coop, measure


def exercise(plan):
    # Use the real global order and explicitly test refusal of broken grids.
    data = []
    for i in range(plan["batches"]):
        samples = []
        for r, path, t, name, pos in measure.expected_cells(plan, measure.batch_rounds(plan, i)):
            corpus = Path(path).stem
            variant = name.split("@")[0].split("_")[1]
            wall = {"base": 1., "star": .96, "route": .962}[variant]
            if corpus != "wikidata":
                wall = {"base": 1., "star": 1.025, "route": .94}[variant]
            samples.append(dict(round=r, file=path, threads=t, arm=name, position=pos,
                                rss_kb=100, hash=score.HASH[corpus], termination="success",
                                err="", wall=wall, cpu=wall * 7))
        data.append(dict(index=i, effort_seconds=10, samples=samples))
    samples = measure.verify_grid(plan, data)
    good = score.price(samples)
    require(good["verdict"] == "PASS" and good["retained"] and good["repaired"]
            and not good["clear"], "retention case")
    for file, field, value in (("text", "route_over_base", 1.016),
                               ("wikidata", "route_over_star", 1.011),
                               ("runs", "route_over_star", 1.001)):
        bad = deepcopy(good["cells"])
        bad["default"][file][field]["ratio"] = value
        require(score.decide(bad)["verdict"] == "HOLD", field)
    bad = deepcopy(good["cells"])
    bad["jcc32"]["records"]["rss_over_base"] = 1.11
    require(score.decide(bad)["verdict"] == "HOLD", "memory")
    clear = deepcopy(good["cells"])
    for table in clear.values():
        table["wikidata"]["route_over_star"].update(ratio=.98, hi=.99)
        table["pattern"]["route_over_base"]["ratio"] = 1.01
    require(score.decide(clear)["verdict"] == "PASS" and score.decide(clear)["clear"], "clear gain")
    for fault in ("hash", "order", "incomplete"):
        corrupt = deepcopy(data)
        if fault == "hash":
            corrupt[0]["samples"][0]["hash"] = "changed"
        elif fault == "order":
            corrupt[0]["samples"].reverse()
        else:
            corrupt.pop()
        try:
            measure.verify_grid(plan, corrupt)
        except measure.MeasureError:
            continue
        raise ValueError("accepted " + fault)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--live", action="store_true", help="also build and run all six clocks")
    opt = ap.parse_args()
    plan = json.loads(build.PLAN.read_text())
    coop.validate(plan)
    err = measure.validate_measure(plan)
    require(not err, err)
    build.validate_sources(plan)
    m = plan["measure"]
    require(m["ab"] == build.DRIVER and plan["prepare_ab"] == [*measure.PREPARE, "--locked"],
            "stock ab prepare")
    require(m["arms"] == [f"{a}@{build.CHILD}" for a in build.ARMS]
            and m["threads"] == [10], "arm grid")
    require(m["files"] == json.loads(build.screen.V5.read_text())["measure"]["files"],
            "corpus set")
    require(set(m["builds"]) == {build.DRIVER, build.CHILD}, "unpinned runner")
    require(plan["batches"] * plan["rounds_per_batch"] == score.N, "wrong round count")
    require("env.post_mtf_build" in m["regime"]["equal"], "build drift allowed")
    subprocess.run(["bash", "-n", build.CHILD], check=True)
    for path in m["builds"]:
        require(os.access(path, os.X_OK), path)
    for path, want in m["files"].items():
        if opt.live or Path(path).is_file():
            require(build.screen.sha(Path(path)) == want, path)
    for arm in build.ARMS:
        layout, features, flags = build.specification(arm)
        require("M" in flags and "atlas-magic-avx2" in features, "scanner")
        require(("retained-ranks" in features) != arm.endswith("_base"), "matched control")
        require((build.FEATURE in features) == arm.endswith("_route"), "dispatch")
        require(layout in build.screen.BUILDS, layout)
    exercise(plan)
    if opt.live:
        env = json.loads(subprocess.check_output([build.DRIVER, "env", "--facts"]))
        require(env["post_mtf_build"]["pin"] == build.head(), "wrong head")
        for arm in build.ARMS:
            reply = subprocess.check_output([build.CHILD, "validate", "--arms", arm], text=True)
            require(reply.strip() == "ab validate/1 parallel", arm)
            for file in m["files"]:
                raw = subprocess.check_output([build.CHILD, "child", arm, "10", file])
                record = json.loads(raw)
                require(record["hash"] == score.HASH[Path(file).stem], (arm, file))
        print("Six live clocks x six digests, no fallback")
    print("PASS", build.RECIPE, coop.registration_digest(plan))


if __name__ == "__main__":
    main()
