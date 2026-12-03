#!/usr/bin/env python3
"""Branch-only A6a V2 physical wall screen; registration.md is the frozen contract."""

from __future__ import annotations

import argparse
import json
import math
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
import forward_adopt as fa  # noqa: E402
from mtf_fold import paired_ratio_ci  # noqa: E402

BASE = "59065a5b73c5406e8c035a0e6b5136df929b39c8"
CANDIDATE = "6908d990ae94ec0648a7902d3aacd31633771e2e"
PRIMARY = ("wikidata", "text")
COUNTS = (1, 4, 8, 12)
GUARDS = ("records", "random", "runs", "pattern", "onebyte")
CELLS = tuple((name, k) for name in PRIMARY for k in COUNTS) + tuple(
    (name, k) for name in GUARDS for k in (1, 8)
)
ROUNDS = 10
SOURCE_PATHS = ("Cargo.toml", "Cargo.lock", "src", "examples", "tests", "benches")


def score(rows, refs, *, rounds=ROUNDS, cells=CELLS):
    """Reject incomplete/invalid evidence before interpreting any primary gain."""
    indexed = {}
    orders = {}
    for row in rows:
        try:
            corpus = row.get("corpus") or Path(row["file"]).stem
            k, r = int(row["threads"]), int(row["round"])
            arm = fa.canonical_arm(row["arm"])
            key = (corpus, k, r, arm)
            if (corpus, k) not in cells or not 0 <= r < rounds or key in indexed:
                raise ValueError("duplicate or unexpected cell/round")
            if row.get("err") or row["out"] != refs[corpus]["out"]:
                raise ValueError("decoder error or output length mismatch")
            if row.get("hash") != refs[corpus]["hash"]:
                raise ValueError("timed output hash mismatch")
            for field in ("wall", "cpu", "rss_kb"):
                if not math.isfinite(row[field]) or row[field] <= 0:
                    raise ValueError(f"invalid {field}")
            # ab's pre-run quiet check does not cover interference during decoding.
            for field, limit in (("others_busy", 1.5), ("steal_pct", 0), ("throttled_ms", 0)):
                value = row[field]
                if not math.isfinite(value) or value > limit:
                    raise ValueError(f"invalid machine condition {field}")
            indexed[key] = row
            orders.setdefault((corpus, k, r), []).append(arm)
        except (KeyError, ValueError, TypeError, fa.InvalidRun) as error:
            return {"verdict": "VOID", "reason": str(error), "cells": {}}
    if len(indexed) != len(cells) * rounds * 2:
        return {"verdict": "VOID", "reason": "incomplete registered grid", "cells": {}}
    result = {}
    for name, k in cells:
        if rounds < 2:
            return {"verdict": "SMOKE", "reason": "not target evidence", "cells": {}}
        if any(
            orders[(name, k, r)] != (["base", "cand"] if r % 4 in (0, 3) else ["cand", "base"])
            for r in range(rounds)
        ):
            return {
                "verdict": "VOID",
                "reason": "paired arm order differs from registration",
                "cells": {},
            }
        b = [indexed[(name, k, r, "base")] for r in range(rounds)]
        c = [indexed[(name, k, r, "cand")] for r in range(rounds)]
        measures = {}
        for field in ("wall", "cpu", "rss_kb"):
            ratio, lo, hi = paired_ratio_ci([x[field] for x in c], [x[field] for x in b])
            measures[field] = {
                "base_median": statistics.median(x[field] for x in b),
                "candidate_median": statistics.median(x[field] for x in c),
                "ratio": ratio,
                "ci95": [lo, hi],
            }
        w = measures["wall"]
        classification = "HARM" if w["ci95"][0] > 1 else "WIN" if w["ci95"][1] < 1 else "UNCERTAIN"
        result[f"{name}/{k}"] = {"class": classification, **measures}
    primary = [result[f"{name}/{k}"] for name, k in cells if name in PRIMARY]
    harm = any(c["class"] == "HARM" for c in primary)
    gain = any(c["class"] == "WIN" for c in primary)
    secondary = {key: value for key, value in result.items() if key.split("/")[0] in GUARDS}
    return {
        "verdict": "REGRESSES" if harm else "PROMISING" if gain else "INCONCLUSIVE",
        "scope": "diagnostic only; ordinary production admission and all guard rules remain",
        "cells": result,
        "secondary_costs": {
            key: value["wall"] for key, value in secondary.items() if value["wall"]["ratio"] > 1
        },
        "memory_flags": [key for key, value in result.items() if value["rss_kb"]["ratio"] > 1.1],
    }


def build(out, tmp, smoke):
    """Compile immutable arm trees in separate target directories."""
    bins, metadata = {}, {}
    env = {k: v for k, v in os.environ.items() if k not in fa.RUSTFLAGS_ENV_VARS}
    if not smoke:
        env["RUSTUP_TOOLCHAIN"] = "1.99.1"
    for label, sha in (("base", BASE), ("cand", CANDIDATE)):
        if subprocess.run(
            ["git", "cat-file", "-e", f"{sha}^{{commit}}"],
            cwd=ROOT,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        ).returncode:
            subprocess.run(["git", "fetch", "--no-tags", "origin", sha], cwd=ROOT, check=True)
        source = tmp / label
        source.mkdir()
        archive = tmp / f"{label}.tar"
        with archive.open("wb") as stream:
            subprocess.run(
                ["git", "archive", sha, *SOURCE_PATHS], cwd=ROOT, stdout=stream, check=True
            )
        with tarfile.open(archive) as stream:
            stream.extractall(source, filter="data")
        target = tmp / f"target-{label}"
        command = ["cargo", "build", "--locked", "--release", "--example", "ab"]
        if label == "base":
            command += ["--example", "windows"]
        subprocess.run(
            command, cwd=source, env={**env, "CARGO_TARGET_DIR": str(target)}, check=True
        )
        bins[f"{label}_ab"] = target / "release/examples/ab"
        metadata[label] = {"commit": sha, "binary_sha256": fa.sha256_file(bins[f"{label}_ab"])}
        if label == "base":
            bins["windows"] = target / "release/examples/windows"
    if metadata["base"]["binary_sha256"] == metadata["cand"]["binary_sha256"]:
        raise fa.InvalidRun("identical candidate and baseline binaries")
    fa.save(out / "binaries.json", metadata)
    return bins


def run(out, smoke=False):
    """Execute the registered paired grid and preserve one outcome."""
    out = out.resolve()
    out.mkdir(exist_ok=True)
    if not smoke:
        fa.check_baseline_env()
        if fa.output("git", "status", "--porcelain", "--untracked-files=no", cwd=ROOT):
            raise fa.InvalidRun("tracked recipe checkout is dirty")
    toolchain = fa.output("rustc", "-Vv")
    if not smoke and not toolchain.startswith("rustc 1.99.1 "):
        raise fa.InvalidRun("registered Rust 1.99.1 required")
    (out / "toolchain.txt").write_text(toolchain + "\n")
    shutil.copyfile(HERE / "registration.md", out / "registration.md")
    fa.save(
        out / "helper-sha256.json",
        {
            str(p.relative_to(ROOT)): fa.sha256_file(p)
            for p in (
                HERE / "screen.py",
                HERE / "run.sh",
                ROOT / "bench/forward_adopt.py",
                ROOT / "bench/mtf_fold.py",
                ROOT / "bench/wikidata.py",
            )
        },
    )
    host = fa.check_host_i9(out, require_i9=not smoke)
    fa.save(
        out / "provenance.json",
        {
            "recipe_head": fa.output("git", "rev-parse", "HEAD", cwd=ROOT),
            "base": BASE,
            "candidate": CANDIDATE,
            "smoke": smoke,
            "rounds": 1 if smoke else ROUNDS,
            "primary_counts": COUNTS,
            "cells": CELLS,
            "settle_s": 0 if smoke else 1,
        },
    )
    tmp = out / "build"
    tmp.mkdir()
    bins = build(out, tmp, smoke)
    files, refs = fa.prepare_inputs(out, tmp, bins, root=ROOT, smoke=smoke)
    fa.verify_parity(out, bins, files, refs, cells=CELLS)
    fa.save(out / "references.json", refs)
    facts = fa.output(str(bins["base_ab"]), "env", "--facts")
    (out / "env-facts.json").write_text(facts + "\n")
    if not smoke:
        fa.check_no_quota(json.loads(facts))
    rows = []
    for number, (names, counts) in enumerate(
        ((PRIMARY, (1,)), (PRIMARY, (4, 8, 12)), (GUARDS, (1,)), (GUARDS, (8,)))
    ):
        rows += fa.run_ab_group(
            bins["base_ab"],
            bins["cand_ab"],
            out / f"paired-{number}.jsonl",
            arm_name=fa.arm_for_threads(counts[0]),
            counts=counts,
            corpus_paths=[files[name] for name in names],
            rounds=1 if smoke else ROUNDS,
            pin_cpu=host["pin_cpu"],
            prespin_ms=0 if smoke else 100,
            settle_s="0" if smoke else "1",
            max_busy="999" if smoke else "1.5",
            machine_state=not smoke,
        )
    result = {"verdict": "SMOKE", "scope": "not target evidence"} if smoke else score(rows, refs)
    fa.save(out / "summary.json", result)
    (out / "outcome.txt").write_text(result["verdict"] + "\n")
    # Build trees are disposable; keep the evidence tarball compact. No source checkout is changed.
    shutil.rmtree(tmp)
    return result


def main():
    """Run the screen, recording a fail-closed outcome on operational errors."""
    if (HERE / "WITHDRAWN.md").exists():
        raise SystemExit("Withdrawn duplicate: use the authoritative a6a-v2-i9-screen recipe")
    parser = argparse.ArgumentParser(__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    try:
        result = run(args.out, args.smoke)
    except (fa.InvalidRun, subprocess.SubprocessError, OSError, ValueError) as error:
        args.out.mkdir(exist_ok=True, parents=True)
        result = {"verdict": "VOID", "reason": str(error)}
        fa.save(args.out / "summary.json", result)
        (args.out / "outcome.txt").write_text("VOID\n")
    print(json.dumps(result, indent=2))
    return int(result["verdict"] == "VOID")


if __name__ == "__main__":
    sys.exit(main())
