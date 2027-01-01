#!/usr/bin/env python3
"""Recompute a diagnostic from the unpacked bundle at the recipe pin. Never publish prices."""
import argparse
import collections
import gzip
import json
import re
from pathlib import Path

from counters import ROUTE_FILES, HZ, PASSES, WORKERS, event_name, profile, reduce_samples
from prepare import BENCH, FROZEN, measure, recipe
from release_account import Account, COMMIT
from study import PLAN, ROUNDS, kernel_work, perturbations, score, valid_windows


def require(valid, message):
    if not valid:
        raise ValueError(message)


def trial(r, after):
    """Recreate each period total from the per-call, per-thread records."""
    cell, windows = r["cell"], r["windows"]
    calls = PLAN["calls"][ROUTE_FILES[cell][0]] if cell in ROUTE_FILES else 1
    expected = None if cell in ROUTE_FILES else kernel_work(int(cell.split("-")[-1]))
    require(valid_windows(windows, after, calls) and r["work"] == expected, "work/window mismatch")
    raw = dict(samples=r["samples"], lost=r["lost"], cells={}, places={}, user_only=set())
    totals = {}
    for k in ("cells", "places"):
        total = collections.Counter()
        for *key, value in r[k]:
            event = key[0]
            require(value > 0 and event.endswith(":u") and not key[-1], "bad user event")
            require(tuple(key) not in raw[k], "duplicate sample key")
            if k == "cells":
                require(0 <= key[1] < calls, "bad call index")
            raw["user_only"].add(event)
            raw[k][tuple(key)] = value
            total[event_name(event)] += value
        totals[k] = total
    require(totals["cells"] == totals["places"], "address and stage sums differ")
    require(totals["cells"].keys() == r["samples"].keys(), "missing events")
    row = reduce_samples(raw, windows, r["group"])
    require(row["periods"] == r["periods"], "period sums differ")
    return {k: v for k, v in r.items() if k not in ("cells", "places")}


def verify(out):
    def read(name):
        return json.loads((out / (name + ".json")).read_text())

    def lines(name):
        return [json.loads(s) for s in (out / (name + ".jsonl")).read_text().splitlines()]

    account = Account()
    run, frozen, receipt = read("run"), read("predictions"), read("freeze")
    require((out / "outcome.txt").read_text().startswith("RECORDED") and
            not (out / "bundle-omitted.txt").exists(), "incomplete attempt")
    require(run["pin"] == (out / "commit.txt").read_text().strip() == measure.commit_of("HEAD"),
            "check out the reviewed recipe pin")
    require(run["passes"] == PASSES and run["hz"] == HZ and
            run["preflight"].keys() == PASSES.keys(), "pass mismatch")
    cpu = run["machine"]
    require(cpu["cpu"] == account.identity["machine"] and cpu["smt"] == "1"
            and cpu["cpus_allowed"] == 20 and len(set(run["cores"])) == 10, "wrong machine")
    manifest = run["manifest"]
    inputs = {k: v["sha256"] for k, v in {**account.plan["files"], **account.frozen["files"]}.items()}
    require(manifest["source"] == COMMIT and manifest["data"] == BENCH and manifest["inputs"] == inputs
            and manifest["rustc"] == account.identity["rustc"] and manifest["scripts"] == recipe()
            and manifest["build"] == "--release --locked default", "manifest mismatch")
    for name in ("recal_driver", "kernel", "windows"):
        require(re.fullmatch("[0-9a-f]{64}", manifest["binaries"][name]), "missing binary hash")
    require(frozen == account.frozen and receipt["sha256"] == FROZEN == manifest["predictions"]
            == measure.sha256(out / "predictions.json"), "changed forecasts")
    after = receipt["written_at_monotonic_ns"]
    scores = score(frozen, after, lines("walls"))
    require(scores == read("scores"), "score drift")
    with gzip.open(out / "samples.jsonl.gz", "rt") as stream:
        rows = [trial(json.loads(s), after) for s in stream]
    profiles = profile(rows, ROUNDS)
    cells = set(ROUTE_FILES) | {f"{k}-{w}" for w in WORKERS for k in ("open", "lazy")}
    require(profiles.keys() == cells and profiles == read("profiles"), "profile drift")
    effects = perturbations(lines("control"), profiles)
    require(effects == read("perturbations"), "perturbation drift")
    return dict(pin=run["pin"], trials=len(rows), coverage={k: p["coverage"] for k, p in profiles.items()},
                scores=scores, diagnostic_only=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    print(json.dumps(verify(parser.parse_args().directory), indent=2))
