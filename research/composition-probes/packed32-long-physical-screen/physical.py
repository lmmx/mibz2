#!/usr/bin/env python3
"""Registered physical screen; all decoding remains in the existing Rust libraries."""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
from forward_adopt import (  # noqa: E402
    check_baseline_env,
    check_host_i9,
    check_no_quota,
    prepare_inputs,
    save,
    sha256_file,
)
from mtf_fold import paired_ratio_ci  # noqa: E402

ARMS = ("ship", "dense", "packed-a", "packed-b", "long16", "packed32")
PAIRS = {
    "aa": ("packed-b", "packed-a"),
    **{
        f"{candidate}/{base}": (candidate, base)
        for candidate in ("long16", "packed32")
        for base in ("dense", "packed-a", "ship")
    },
}
CELLS = tuple((c, t) for c in ("wikidata", "text") for t in (1, 4, 8, 10, 12)) + tuple(
    (c, t) for c in ("records", "random", "runs", "pattern", "onebyte") for t in (1, 8)
)
ROUNDS = 9


def contrast(cells):
    """Keep primary harm, resource costs and gain distinct from adoption."""
    primary = [v for k, v in cells.items() if k.split("/")[0] in ("wikidata", "text")]
    if any(v["wall"][1] > 1 for v in primary):
        return "REGRESSES"
    if any(v["wall"][2] < 1 for v in primary):
        return "GAIN"
    return "INCONCLUSIVE"


def analyse(rows, cells=CELLS, rounds=ROUNDS, *, enforce_aa=True):
    """Require the full frozen grid and report matched and shipped contrasts."""
    expected = {(c, t, r, a) for c, t in cells for r in range(rounds) for a in ARMS}
    indexed = {}
    for row in rows:
        key = (row["corpus"], row["threads"], row["round"], row["arm"])
        if key in indexed or key not in expected:
            raise ValueError(f"duplicate or unexpected row {key}")
        if any(
            not isinstance(row[k], (int, float)) or not math.isfinite(row[k]) or row[k] <= 0
            for k in ("wall", "rss_kib", "bytes", "repeats")
        ):
            raise ValueError(f"invalid measurement {key}")
        if (
            type(row["workers"]) is not int
            or row["workers"] < 0
            or row["workers"] > row["threads"]
            or type(row["requested_workers"]) is not int
            or type(row["total_threads"]) is not int
            or row["total_threads"] > row["threads"]
            or type(row["bytes"]) is not int
            or type(row["repeats"]) is not int
            or row["repeats"] > 64
        ):
            raise ValueError("invalid worker count")
        indexed[key] = row
    if set(indexed) != expected:
        raise ValueError("incomplete paired grid")
    comparisons = {name: {} for name in PAIRS}
    plans = {}
    for c, t in cells:
        arms = {a: [indexed[c, t, r, a] for r in range(rounds)] for a in ARMS}
        for r in range(rounds):
            if (
                len({arms[a][r]["bytes"] for a in ARMS}) != 1
                or len({arms[a][r]["repeats"] for a in ARMS}) != 1
            ):
                raise ValueError("unmatched output or repetition contract")
        for a in ARMS:
            ancillary = 3 if a == "ship" else 2
            requested = 0 if t == 1 else t - ancillary
            expected_workers = 0 if t == 1 else t - 2
            if any(
                row["requested_workers"] != requested
                or row["total_threads"] != (1 if t == 1 else row["workers"] + ancillary)
                for row in arms[a]
            ):
                raise ValueError("incorrect total-thread accounting")
            counts = {row["workers"] for row in arms[a]}
            if len(counts) != 1 or (a != "ship" and counts != {expected_workers}):
                raise ValueError("unmatched or varying worker plan")
        plans[f"{c}/{t}"] = {
            a: {k: arms[a][0][k] for k in ("workers", "requested_workers", "total_threads")}
            for a in ARMS
        }
        for name, (numerator, denominator) in PAIRS.items():
            n, b = arms[numerator], arms[denominator]
            comparisons[name][f"{c}/{t}"] = {
                "wall": paired_ratio_ci([r["wall"] for r in n], [r["wall"] for r in b]),
                "base_wall_s": statistics.median(r["wall"] for r in b),
                "candidate_wall_s": statistics.median(r["wall"] for r in n),
                "rss_ratio": statistics.median(x["rss_kib"] / y["rss_kib"] for x, y in zip(n, b)),
                "base_rss_kib": statistics.median(r["rss_kib"] for r in b),
                "candidate_rss_kib": statistics.median(r["rss_kib"] for r in n),
            }
    # A/A is a validity control, never selective pair rejection or resampling.
    if enforce_aa and any(not 0.97 <= v["wall"][0] <= 1.03 for v in comparisons["aa"].values()):
        raise ValueError("A/A geometric mean ratio differs by more than 3%; preserve all rows")
    assessments = {name: contrast(panel) for name, panel in comparisons.items() if name != "aa"}
    verdicts = {}
    for candidate in ("long16", "packed32"):
        answers = [assessments[f"{candidate}/{base}"] for base in ("dense", "packed-a", "ship")]
        verdicts[candidate] = (
            "REGRESSES"
            if "REGRESSES" in answers
            else "TRANSFERS"
            if all(answer == "GAIN" for answer in answers)
            else "INCONCLUSIVE"
        )
    costs = {
        name: {
            k: v
            for k, v in panel.items()
            if v["rss_ratio"] > 1.1
            or (k.split("/")[0] not in ("wikidata", "text") and v["wall"][0] > 1.05)
        }
        for name, panel in comparisons.items()
        if name != "aa"
    }
    return {
        "verdicts": verdicts,
        "assessments": assessments,
        "comparisons": comparisons,
        "costs_requiring_assessment": costs,
        "worker_plans": plans,
    }


def call(driver, arm, path, threads, repeats=1, timeout=120):
    """Measure one fresh process with a bounded runtime."""
    text = subprocess.check_output(
        [str(driver), arm, str(path), str(threads), str(repeats), "time"],
        text=True,
        timeout=timeout,
    )
    return json.loads(text)


def parity(driver, arm, path, threads, reference):
    """Compare the complete output with the independent libbzip2 digest."""
    digest = hashlib.sha256()
    size = 0
    # Spool stdout so even a hung verification has a finite timeout; no output
    # retained in the evidence bundle, only the independent digest/length receipt.
    import tempfile

    with tempfile.TemporaryFile() as output:
        subprocess.run(
            [str(driver), arm, str(path), str(threads), "1", "verify"],
            stdout=output,
            check=True,
            timeout=120,
        )
        output.seek(0)
        while chunk := output.read(1 << 20):
            digest.update(chunk)
            size += len(chunk)
    receipt = {"sha256": digest.hexdigest(), "out": size}
    if receipt != reference:
        raise ValueError(f"parity failure: {arm} {path} {threads}")
    return receipt


def validate_quota(facts):
    """Prospective physical validity accepts an explicit unlimited quota only."""
    quota = facts.get("cpu_quota")
    if (
        not isinstance(quota, dict)
        or quota.get("state") != "unlimited"
        or quota.get("cpus") is not None
    ):
        raise ValueError("physical screen needs explicit unlimited cpu_quota evidence")
    check_no_quota(facts)


def validate_sources():
    """Check frozen dependency trees without needing ancestors in a shallow clone."""
    pins = json.loads((HERE / "physical-source-pins.json").read_text())
    for path, expected in pins.items():
        actual = subprocess.check_output(
            ["git", "rev-parse", f"HEAD:{path}"], cwd=ROOT, text=True
        ).strip()
        if actual != expected:
            raise ValueError(f"frozen physical source changed: {path}")
    return pins


def run(out, smoke):
    """Prepare inputs, verify both arms and execute the finite paired grid."""
    check_baseline_env()
    source_pins = validate_sources()
    if not smoke and subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True):
        raise ValueError("physical evidence requires a clean ready checkout")
    toolchain = subprocess.check_output(["rustc", "-vV"], text=True)
    (out / "toolchain.txt").write_text(toolchain)
    if not smoke and "release: 1.99.1\n" not in toolchain:
        raise ValueError("physical run requires the registered Rust 1.99.1")
    check_host_i9(out, require_i9=not smoke)
    target = ROOT / "target/packed32-long-physical-build"
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    subprocess.run(
        [
            "cargo",
            "build",
            "--release",
            "--locked",
            "--manifest-path",
            str(HERE / "Cargo.toml"),
            "--bin",
            "packed32-long-physical-screen",
        ],
        check=True,
        env=env,
        cwd=ROOT,
    )
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--example", "ab", "--example", "windows"],
        check=True,
        env=env,
        cwd=ROOT,
    )
    driver = target / "release/packed32-long-physical-screen"
    bins = {
        "base_ab": target / "release/examples/ab",
        "windows": target / "release/examples/windows",
    }
    facts = json.loads(subprocess.check_output([str(bins["base_ab"]), "env", "--facts"], text=True))
    save(out / "env-facts.json", facts)
    if not smoke:
        validate_quota(facts)
    scratch = out / "inputs"
    scratch.mkdir()
    files, refs = prepare_inputs(out, scratch, bins, smoke=smoke)
    cells = (("wikidata", 1), ("wikidata", 4), ("text", 4), ("runs", 4)) if smoke else CELLS
    rounds = 2 if smoke else ROUNDS
    save(
        out / "provenance.json",
        {
            "head": subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
            ).strip(),
            "driver_sha256": sha256_file(driver),
            "source_pins": source_pins,
            "registration_sha256": sha256_file(HERE / "PHYSICAL.md"),
            "smoke": smoke,
            "tree": subprocess.check_output(
                ["git", "rev-parse", "HEAD^{tree}"], cwd=ROOT, text=True
            ).strip(),
            "cells": cells,
            "rounds": rounds,
            "source_sha256": {
                p.relative_to(ROOT).as_posix(): sha256_file(p)
                for p in [
                    HERE / "src/main.rs",
                    HERE / "physical.py",
                    ROOT / "src/read.rs",
                    ROOT / "src/parallel.rs",
                    ROOT / "bench/forward_adopt.py",
                    ROOT / "bench/mtf_fold.py",
                ]
            },
        },
    )
    receipts = []
    for corpus, threads in cells:
        for arm in ARMS:
            receipts.append(
                {
                    "corpus": corpus,
                    "threads": threads,
                    "arm": arm,
                    **parity(driver, arm, files[corpus], threads, refs[corpus]),
                }
            )
    save(out / "parity.json", receipts)
    deadline = time.monotonic() + 900
    rows = []
    warmups = []
    with (out / "rows.jsonl").open("w") as raw:
        for corpus, threads in cells:
            warm = []
            for arm in ARMS:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise ValueError("finite measurement deadline exhausted during warmup")
                warm.append(call(driver, arm, files[corpus], threads, timeout=min(120, remaining)))
            warmups.append({"corpus": corpus, "threads": threads, "arms": dict(zip(ARMS, warm))})
            save(out / "warmups.json", warmups)
            repeats = 1 if smoke else min(64, max(1, math.ceil(0.2 / min(r["wall"] for r in warm))))
            for r in range(rounds):
                time.sleep(0 if smoke else 2)
                for arm in ARMS[r % len(ARMS) :] + ARMS[: r % len(ARMS)]:
                    remaining = deadline - time.monotonic()
                    if remaining <= 0:
                        raise ValueError("finite measurement deadline exhausted")
                    row = call(driver, arm, files[corpus], threads, repeats, min(120, remaining))
                    if row["bytes"] != refs[corpus]["out"]:
                        raise ValueError("timed output size mismatch")
                    row.update(corpus=corpus, threads=threads, round=r, arm=arm, repeats=repeats)
                    raw.write(json.dumps(row) + "\n")
                    raw.flush()
                    rows.append(row)
    result = analyse(rows, cells, rounds, enforce_aa=not smoke)
    if smoke:
        result["verdicts"] = {a: "SMOKE-NOT-EVIDENCE" for a in ("long16", "packed32")}
    save(out / "summary.json", result)
    (out / "outcome.txt").write_text(
        "; ".join(f"{a}: {v}" for a, v in result["verdicts"].items()) + "\n"
    )
    # Input files can exceed the bundle's limit; their exact hashes suffice.
    import shutil

    shutil.rmtree(scratch)


def score(out):
    """Reproduce a verdict only from complete parity and raw evidence."""
    if (out / "outcome.txt").read_text().startswith("VOID"):
        raise ValueError("the attempt recorded VOID; preserve its disposition")
    provenance = json.loads((out / "provenance.json").read_text())
    smoke = provenance["smoke"]
    cells = tuple(tuple(c) for c in provenance["cells"])
    rounds = provenance["rounds"]
    if not smoke:
        if provenance["source_pins"] != json.loads(
            (HERE / "physical-source-pins.json").read_text()
        ):
            raise ValueError("physical dependency pins differ from registration")
        if provenance["registration_sha256"] != sha256_file(HERE / "PHYSICAL.md"):
            raise ValueError("use the frozen registration/scorer at its exact pin")
        if cells != CELLS or rounds != ROUNDS:
            raise ValueError("physical registration grid changed")
        validate_quota(json.loads((out / "env-facts.json").read_text()))
        host = json.loads((out / "host.json").read_text())
        if (
            not host["require_i9"]
            or host["n_cores"] != 10
            or host["n_cpus"] != 20
            or len(host["cpus_allowed"]) != 20
            or "i9-10900K" not in (out / "lscpu.txt").read_text()
        ):
            raise ValueError("physical host prerequisite was not established")
        if "release: 1.99.1\n" not in (out / "toolchain.txt").read_text():
            raise ValueError("physical toolchain differs from registration")
    refs = json.loads((out / "inputs.json").read_text())
    parity_rows = json.loads((out / "parity.json").read_text())
    expected = {(c, t, a) for c, t in cells for a in ARMS}
    observed = set()
    for row in parity_rows:
        key = (row["corpus"], row["threads"], row["arm"])
        if key in observed or key not in expected:
            raise ValueError("duplicate or unexpected parity receipt")
        observed.add(key)
        if any(row[k] != refs[row["corpus"]][k] for k in ("sha256", "out")):
            raise ValueError("invalid parity receipt")
    if observed != expected:
        raise ValueError("incomplete parity receipts")
    rows = [json.loads(line) for line in (out / "rows.jsonl").read_text().splitlines()]
    result = analyse(rows, cells, rounds, enforce_aa=not smoke)
    if smoke:
        result["verdicts"] = {a: "SMOKE-NOT-EVIDENCE" for a in ("long16", "packed32")}
    return result


def main():
    """Run or read back one immutable evidence directory."""
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--score", action="store_true")
    args = parser.parse_args()
    if args.score:
        print(json.dumps(score(args.out), indent=2))
        return
    try:
        run(args.out, args.smoke)
    except Exception as exc:
        (args.out / "outcome.txt").write_text(f"VOID: {exc}\n")
        raise


if __name__ == "__main__":
    main()
