"""Read the complete i9 grid for middle-workers-open. No production verdict."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tarfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))
import coop_decoder  # noqa: E402
import coop_measure  # noqa: E402
import cooperative  # noqa: E402
import primary_tradeoff  # noqa: E402

RECIPE = "bench-middle-workers-open-i9"
PLAN = json.loads((ROOT / "bench" / "cooperative" / f"{RECIPE}.json").read_text())
HASHES = {
    "wikidata": "a8830caee5c511a6",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
    "pattern": "ef99ff17b498f7af",
    "onebyte": "1aa4610b00f53f56",
}


def carry(pin):
    """Both arms run in the same example at the exact decoder source."""
    if not re.fullmatch("[0-9a-f]{40}", pin):
        raise ValueError("need a full ready pin")
    subprocess.run(
        [
            "git",
            "diff",
            "--quiet",
            PLAN["roles"]["candidate"],
            pin,
            "--",
            "src",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "examples/ab.rs",
            "tests/common",
            ".cargo",
            "build.rs",
            "bench/coop_measure.py",
            "bench/cooperative.py",
            "bench/coop_decoder.py",
            "bench/primary_tradeoff.py",
        ],
        cwd=ROOT,
        check=True,
    )


def read_bundle(path, pin, receipt):
    carry(pin)
    if not (
        receipt["event"] == "evidence"
        and receipt["head"] == pin
        and receipt["attempt"].startswith(f"{RECIPE}/")
        and receipt["completeness"] == "final"
        and receipt["roles"] == PLAN["roles"]
        and receipt["registration"] == cooperative.registration_digest(PLAN)
        and receipt["sha256"] == hashlib.sha256(path.read_bytes()).hexdigest()
    ):
        raise ValueError("wrong receipt or bundle digest")
    verified = cooperative.verify_bundle(path)
    if verified["registration"] != cooperative.registration_digest(PLAN):
        raise ValueError("foreign registration")
    with tarfile.open(path, "r:gz") as tf:
        # verify_bundle has checked the batch digests, identity and completeness.
        names = [m.name for m in tf if m.isfile()]
        if len(names) != len(set(names)):
            raise ValueError("duplicate bundle member")
        root = next(name.rsplit("/", 1)[0] for name in names if name.endswith("/plan.json"))
        plan = json.load(tf.extractfile(f"{root}/plan.json"))
        identity = json.load(tf.extractfile(f"{root}/identity.json"))
        comp = json.load(tf.extractfile(f"{root}/completeness.json"))
        if comp["attempt"] != receipt["attempt"]:
            raise ValueError("wrong attempt")
        if identity["pin"] != pin or identity["host"] != "louis-3xs":
            raise ValueError("wrong dispatched pin or workstation")
        batches = [
            json.load(tf.extractfile(f"{root}/batch-{i:04d}.json")) for i in range(PLAN["batches"])
        ]
    return score(batches, plan)


def check_machine(machine):
    env = machine["env"]
    cpus = list(range(20))
    if not (
        machine["machine"] == "x86_64"
        and env["cores"] == 10
        and env["core_cpus"] == [f"{i},{i + 10}" for i in range(10)]
        and machine["affinity"] == env["cpus_allowed"] == cpus
        and env["cpu_quota"]["state"] == "unlimited"
        and env["cpu_quota"]["cpus"] is None
        and machine["files"] == PLAN["measure"]["files"]
        and re.fullmatch("[a-f0-9]{64}", machine["executables"][PLAN["measure"]["ab"]])
    ):
        raise ValueError("wrong topology, quota, input or executable")


def compare(cells, candidate, base):
    ratios = {}
    for name, factor in (("wall", 1000), ("cpu", 1000), ("rss_kb", 1 / 1024)):
        pairs = [(row[candidate][name], row[base][name]) for row in cells]
        gm, lo, hi = coop_decoder.geo_ci([a / b for a, b in pairs])
        ratios["rss" if name == "rss_kb" else name] = {
            "point": gm,
            "lo": lo,
            "hi": hi,
            "base_median": factor * statistics.median(b for _, b in pairs),
            "candidate_median": factor * statistics.median(a for a, _ in pairs),
            "paired_delta_mean": factor * statistics.mean(a - b for a, b in pairs),
        }
    w = ratios["wall"]
    ratios["throughput"] = {"point": 1 / w["point"], "lo": 1 / w["hi"], "hi": 1 / w["lo"]}
    return ratios


def score(batches, plan=PLAN):
    samples = coop_measure.verify_grid(plan, batches)
    for batch in batches:
        check_machine(batch["machine"])
    eager, lazy, shipped = PLAN["measure"]["arms"]
    rows = {}
    for s in samples:
        corpus = Path(s["file"]).stem
        if not (s["hash"] == HASHES[corpus] and math.isfinite(s["rss_kb"]) and s["rss_kb"] > 0):
            raise ValueError(f"output hash or peak RSS invalid on {corpus}")
        rows.setdefault((corpus, s["threads"]), {}).setdefault(s["round"], {})[s["arm"]] = s
    out = []
    for (corpus, t), rounds in rows.items():
        pairs = rounds.values()
        out.append(
            {
                "corpus": corpus,
                "threads": t,
                "n": len(pairs),
                "open_over_eager": compare(pairs, lazy, eager),
                "open_over_shipped": compare(pairs, lazy, shipped),
                "eager_over_shipped": compare(pairs, eager, shipped),
            }
        )

    def primary(which, cells):
        return primary_tradeoff.assess(
            [{"corpus": c["corpus"], "threads": c["threads"], **c[which]["wall"]} for c in cells]
        )

    pinned = [c for c in out if c["threads"] == 5]
    wiki = next(c for c in pinned if c["corpus"] == "wikidata")
    gains = [wiki[k]["wall"]["hi"] < 1 for k in ("open_over_eager", "open_over_shipped")]
    return {
        "units": "ratios candidate/base, absolute wall and CPU in ms, RSS in MiB",
        "pinned_5_wikidata_gain_vs_both": all(gains),
        "pinned_5_primary_tradeoff": primary("open_over_shipped", pinned),
        "fixed_count_primary_tradeoff": primary("open_over_eager", out),
        "cells": out,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pin")
    parser.add_argument("bundle", type=Path, nargs="?")
    parser.add_argument("receipt", type=Path, nargs="?")
    args = parser.parse_args()
    if bool(args.bundle) != bool(args.receipt):
        parser.error("readback needs both a bundle and its evidence.json")
    if args.bundle:
        data = read_bundle(args.bundle, args.pin, json.loads(args.receipt.read_text()))
        print(json.dumps(data, indent=2, allow_nan=False))
    else:
        carry(args.pin)
        print("decoder, build and harness inputs unchanged")
