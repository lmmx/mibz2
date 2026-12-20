"""Check the frozen verdict and expose order sensitivity on the full W1 grid.

Run on an extracted final bundle. The original scorer is authoritative.
The additional breakdowns use every round. No selection or new decision.
"""

from pathlib import Path
from statistics import median
import argparse
import csv
import hashlib
import io
import json
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE / "results"
PIN = "34437afd29b4fe785e1f1d16e3c95a9b0098ddad"
REGISTRATION = "6e584ca73194f24cf5d2a00b54424ee9c3433101561241402320a60438b9bdf8"
SCORE = "research/width-queue-transfer/score.py"
PLAN = "bench/cooperative/bench-width-queue-i9.json"


def readback(directory):
    """Refuse missing or altered inputs before looking at any timing."""
    report = json.loads((directory / "completeness.json").read_bytes())
    if report.get("completeness") != "final" or report.get("registration") != REGISTRATION:
        raise ValueError("requires both completed batches at this registration")
    files = [SCORE, PLAN, "bench/cooperative.py", "bench/coop_measure.py"]
    for item in files:
        frozen = subprocess.check_output(["git", "show", f"{PIN}:{item}"], cwd=ROOT)
        if (ROOT / item).read_bytes() != frozen:
            raise ValueError(f"use the pinned verifier for {item}")
    plan = json.loads((ROOT / PLAN).read_text())
    assert hashlib.sha256((ROOT / SCORE).read_bytes()).hexdigest() == plan["sources"][SCORE]
    forecast = json.loads((OUT / "W1-forecast.json").read_bytes())
    assert forecast == plan["prediction"]
    raw = subprocess.check_output(["python3", "-B", ROOT / SCORE, directory, PIN], cwd=ROOT)
    scored = json.loads(raw)
    if scored["registration"] != REGISTRATION or scored["pin"] != PIN:
        raise ValueError("inconsistent registration or pin")
    observations = {}
    for batch in range(2):
        packet = json.loads((directory / f"batch-{batch:04d}.json").read_bytes())
        assert packet["index"] == batch
        for obs in packet["samples"]:
            k = obs["round"], obs["arm"].split("@")[0]
            assert k not in observations and k[0] // 8 == batch and obs["threads"] == 10
            observations[k] = obs
    assert len(observations) == 64
    return raw, scored, forecast, observations


def pairs(build, observations):
    """Index the verified pairs by global round and preserve their physical positions."""
    tag = {"default": "", "jcc32": "32"}[build]
    for i in range(16):
        row = {"build": build, "round": i, "batch": i // 8}
        for role in ("base", "width"):
            obs = observations[i, role + tag]
            for name in ("position", "wall", "cpu", "rss_kb"):
                row[role + "_" + name] = obs[name]
        row["ratio"] = row["width_wall"] / row["base_wall"]
        row["base_first"] = int(row["base_position"] < row["width_position"])
        yield row


def breakdown(rows, summary, forecast):
    """Describe the two batches and two arm orders. Reconcile the time miss exactly."""
    wall = [x["ratio"] for x in rows]
    assert wall == summary["ratios"] and len(wall) == 16
    assert all(sum(x["base_first"] == i for x in rows) == 8 for i in (0, 1))
    loo = [median(wall[:i] + wall[i + 1 :]) for i in range(16)]

    def compare(key):
        return [median(x["ratio"] for x in rows if x[key] == i) for i in (0, 1)]

    ctrl = summary["control"]["wall_ms"]
    trial = summary["candidate"]["wall_ms"]
    target = forecast["wall_ratio"]
    deltas = {
        "control_shift": (ctrl - forecast["split_measured_ms"]) * target,
        "paired_miss": ctrl * (median(wall) - target),
        "estimator": trial - ctrl * median(wall),
    }
    assert abs(sum(deltas.values()) - trial + forecast["wall_x4_ms"]) < 1e-10
    return dict(
        batch=compare("batch"),
        width_first_then_base_first=compare("base_first"),
        leave_one_out=[min(loo), max(loo)],
        wall_residual_ms=deltas,
    )


def report(directory, check):
    """Publish the approved summary verbatim and keep secondary observations separate."""
    raw, scored, forecast, obs = readback(directory)
    splits = {}
    all_rows = []
    for build, summary in scored["builds"].items():
        rows = list(pairs(build, obs))
        all_rows.extend(rows)
        splits[build] = breakdown(rows, summary, forecast[build])
    text = io.StringIO()
    w = csv.DictWriter(text, list(all_rows[0]), delimiter="\t", lineterminator="\n")
    w.writeheader()
    w.writerows(all_rows)
    for file, data in (
        ("W1-i9.json", raw),
        ("W1-pairs.tsv", text.getvalue().encode()),
        ("W1-splits.json", (json.dumps(splits, indent=2) + "\n").encode()),
    ):
        if check:
            assert data == (OUT / file).read_bytes(), file
        else:
            (OUT / file).write_bytes(data)
    print(scored["verdict"], json.dumps(splits, indent=2))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("directory", type=Path)
    cli.add_argument("--check", action="store_true")
    a = cli.parse_args()
    report(a.directory.resolve(), a.check)
