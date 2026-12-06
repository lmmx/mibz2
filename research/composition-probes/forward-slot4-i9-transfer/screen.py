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

ARMS = ("base", "cand")
CELLS = tuple((c, t) for c in ("wikidata", "text") for t in (1, 4, 8, 12)) + tuple(
    (c, t) for c in ("records", "random", "runs", "pattern", "onebyte") for t in (1, 8)
)
ROUNDS = 9


def classify(cells):
    """Apply primary harm, guard and transfer rules in that order."""
    primary = [v for k, v in cells.items() if k.split("/")[0] in ("wikidata", "text")]
    if any(v["wall"][1] > 1 for v in primary):
        return "REGRESSES"
    repair = any(v["rss_ratio"] > 1.1 for v in cells.values()) or any(
        v["wall"][0] > (1.06 if k.startswith("random/") else 1.05)
        for k, v in cells.items()
        if k.split("/")[0] not in ("wikidata", "text")
    )
    if repair:
        return "NEEDS-REPAIR"
    if any(cells.get(f"wikidata/{t}", {}).get("wall", [1, 1, 1])[2] < 1 for t in (8, 12)):
        return "TRANSFERS"
    return "INCONCLUSIVE"


def analyse(rows, cells=CELLS, rounds=ROUNDS):
    """Reject incomplete pairs and compute registered wall-time intervals."""
    expected = {(c, t, r, a) for c, t in cells for r in range(rounds) for a in ARMS}
    indexed = {}
    for row in rows:
        key = (row["corpus"], row["threads"], row["round"], row["arm"])
        if key in indexed or key not in expected:
            raise ValueError(f"duplicate or unexpected row {key}")
        if not math.isfinite(row["wall"]) or row["wall"] <= 0 or row["rss_kib"] <= 0:
            raise ValueError(f"invalid measurement {key}")
        indexed[key] = row
    if set(indexed) != expected:
        raise ValueError("incomplete paired grid")
    result = {}
    for c, t in cells:
        arms = {a: [indexed[c, t, r, a] for r in range(rounds)] for a in ARMS}
        for b, n in zip(arms["base"], arms["cand"]):
            if any(b[k] != n[k] for k in ("workers", "bytes", "repeats")):
                raise ValueError("unmatched worker, output or repetition contract")
        result[f"{c}/{t}"] = {
            "wall": paired_ratio_ci(
                [r["wall"] for r in arms["cand"]], [r["wall"] for r in arms["base"]]
            ),
            "base_wall_s": statistics.median(r["wall"] for r in arms["base"]),
            "cand_wall_s": statistics.median(r["wall"] for r in arms["cand"]),
            "rss_ratio": statistics.median(
                n["rss_kib"] / b["rss_kib"] for b, n in zip(arms["base"], arms["cand"])
            ),
            "actual_workers": arms["base"][0]["workers"],
        }
    return {"verdict": classify(result), "cells": result}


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


def run(out, smoke):
    """Prepare inputs, verify both arms and execute the finite paired grid."""
    check_baseline_env()
    toolchain = subprocess.check_output(["rustc", "-vV"], text=True)
    (out / "toolchain.txt").write_text(toolchain)
    if not smoke and "release: 1.99.1\n" not in toolchain:
        raise ValueError("physical run requires the registered Rust 1.99.1")
    check_host_i9(out, require_i9=not smoke)
    target = ROOT / "target/forward-slot4-i9-build"
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--manifest-path", str(HERE / "Cargo.toml")],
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
    driver = target / "release/forward-slot4-i9-transfer"
    bins = {
        "base_ab": target / "release/examples/ab",
        "windows": target / "release/examples/windows",
    }
    facts = json.loads(subprocess.check_output([str(bins["base_ab"]), "env", "--facts"], text=True))
    save(out / "env-facts.json", facts)
    if not smoke:
        check_no_quota(facts)
    scratch = out / "inputs"
    scratch.mkdir()
    files, refs = prepare_inputs(out, scratch, bins, smoke=smoke)
    cells = (("wikidata", 1), ("wikidata", 2), ("text", 2), ("runs", 2)) if smoke else CELLS
    rounds = 2 if smoke else ROUNDS
    save(
        out / "provenance.json",
        {
            "head": subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
            ).strip(),
            "driver_sha256": sha256_file(driver),
            "registration_sha256": sha256_file(HERE / "registration.md"),
            "smoke": smoke,
            "cells": cells,
            "rounds": rounds,
            "source_sha256": {
                p.relative_to(ROOT).as_posix(): sha256_file(p)
                for p in [
                    HERE / "src/main.rs",
                    HERE / "screen.py",
                    ROOT / "src/read.rs",
                    ROOT / "src/parallel.rs",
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
            warm = [call(driver, a, files[corpus], threads) for a in ARMS]
            warmups.append({"corpus": corpus, "threads": threads, "arms": dict(zip(ARMS, warm))})
            save(out / "warmups.json", warmups)
            repeats = 1 if smoke else min(64, max(1, math.ceil(0.2 / min(r["wall"] for r in warm))))
            for r in range(rounds):
                time.sleep(0 if smoke else 2)
                for arm in ARMS if r % 2 == 0 else ARMS[::-1]:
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
    result = analyse(rows, cells, rounds)
    if smoke:
        result["verdict"] = "SMOKE-NOT-EVIDENCE"
    save(out / "summary.json", result)
    (out / "outcome.txt").write_text(result["verdict"] + "\n")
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
        if cells != CELLS or rounds != ROUNDS:
            raise ValueError("physical registration grid changed")
        check_no_quota(json.loads((out / "env-facts.json").read_text()))
        host = json.loads((out / "host.json").read_text())
        if not host["require_i9"] or host["n_cores"] != 10 or host["n_cpus"] != 20:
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
    result = analyse(rows, cells, rounds)
    if smoke:
        result["verdict"] = "SMOKE-NOT-EVIDENCE"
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
