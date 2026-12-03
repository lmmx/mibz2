#!/usr/bin/env python3
"""Bounded, diagnostic physical i9 elapsed-wall screen for preserved guarded A6a V2."""

import argparse
import bz2
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile

import forward_adopt as fa
import release_preflight as rp

ROOT = Path(__file__).resolve().parents[1]
CANDIDATE = "6908d990ae94ec0648a7902d3aacd31633771e2e"
BASE = "59065a5b73c5406e8c035a0e6b5136df929b39c8"
PRIMARY = ("wikidata", "text")
GUARDS = ("records", "random", "runs", "pattern", "onebyte")
THREADS = (1, 4, 8, 10, 12)
GUARD_THREADS = (1, 8)
ROUNDS = 8
SETTLE = "0.5"


def cells(smoke=False):
    primary_threads = (1, 2) if smoke else THREADS
    guard_threads = (1, 2) if smoke else GUARD_THREADS
    return tuple((c, t) for c in PRIMARY for t in primary_threads) + tuple(
        (c, t) for c in GUARDS for t in guard_threads
    )


def read_rows(path):
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def classify(judgement):
    if not judgement["valid"]:
        return "VOID"
    if judgement["regressions"]:
        return "REGRESSES"
    if judgement["secondary_failures"] or judgement["memory_failures"]:
        return "GUARD-HOLD"
    if any(
        c["primary"] and c["threads"] in (8, 10, 12) and c["wall_hi95"] < 1
        for c in judgement["cells"].values()
    ):
        return "TRANSFERS"
    return "INCONCLUSIVE"


def judge(rows, refs, smoke=False):
    expected = set(cells(smoke))
    problems = []
    observed = {(r.get("corpus"), r.get("threads")) for r in rows}
    if observed != expected:
        problems.append(
            f"cell coverage mismatch: expected {sorted(expected)}, got {sorted(observed)}"
        )
    if len(rows) != len(expected) * 2 * (2 if smoke else ROUNDS):
        problems.append("timed row count differs from frozen round count")
    for row in rows:
        if not smoke:
            for field, maximum in (("others_busy", 1.5), ("steal_pct", 1.0), ("throttled_ms", 0.0)):
                value = row.get(field)
                if (
                    isinstance(value, bool)
                    or not isinstance(value, (int, float))
                    or not math.isfinite(value)
                    or not 0 <= value <= maximum
                ):
                    problems.append(f"invalid or contaminated timed {field}: {value!r}")
        ref = refs.get(row.get("corpus"), {})
        if row.get("hash") != ref.get("hash") or row.get("out") != ref.get("out"):
            problems.append("timed output differs from untimed libbzip2-verified output")
    result = rp.judge_runs(
        rows,
        required_threads=(1, 2) if smoke else THREADS,
        min_rounds=2 if smoke else ROUNDS,
    )
    result["problems"].extend(problems)
    result["valid"] = result["valid"] and not problems
    result["pass"] = result["pass"] and result["valid"]
    result["verdict"] = "SMOKE-ONLY" if smoke else classify(result)
    return result


def parity(out, bins, files, refs, smoke):
    env = {**os.environ, "AB_SHA256": "1"}
    with (out / "parity.jsonl").open("w", buffering=1) as log:
        for corpus, threads in cells(smoke):
            ref = refs[corpus]
            for label in ("candidate", "base"):
                row = json.loads(
                    subprocess.check_output(
                        [str(bins[label]), "child", "mibz2", str(threads), str(files[corpus])],
                        env=env,
                        text=True,
                        timeout=300,
                    )
                )
                log.write(
                    json.dumps({"build": label, "corpus": corpus, "threads": threads, **row}) + "\n"
                )
                if (
                    row.get("err")
                    or row.get("out") != ref["out"]
                    or row.get("sha256") != ref["sha256"]
                ):
                    raise ValueError(
                        f"libbzip2 byte/SHA-256 parity failed: {label}/{corpus}/{threads}"
                    )
                if not row.get("hash") or ("hash" in ref and row["hash"] != ref["hash"]):
                    raise ValueError(f"parity hash mismatch: {label}/{corpus}/{threads}")
                ref["hash"] = row["hash"]


def run(out, smoke=False):
    recipe = fa.output("git", "rev-parse", "HEAD", cwd=ROOT)
    (out / "commit.txt").write_text(recipe + "\n")
    (out / "commits.txt").write_text(f"recipe {recipe}\ncandidate {CANDIDATE}\nbase {BASE}\n")
    fa.save(
        out / "registration.json",
        {
            "candidate": CANDIDATE,
            "base": BASE,
            "cells": cells(smoke),
            "rounds": 2 if smoke else ROUNDS,
            "settle": "0" if smoke else SETTLE,
            "smoke": smoke,
            "mode": "diagnostic; no adoption or release qualification",
        },
    )
    bad = [key for key in rp._disallowed_build_env() if not (smoke and key == "RUSTUP_TOOLCHAIN")]
    if bad:
        raise ValueError(f"unset build overrides: {bad}")
    if os.environ.get("AB_SHA256") or os.environ.get("AB_WALK_STATS"):
        raise ValueError("unset AB_SHA256 and AB_WALK_STATS before measurement")
    if not smoke and fa.output("git", "status", "--porcelain", cwd=ROOT):
        raise ValueError("recipe checkout must be clean")
    lscpu = fa.output("lscpu")
    (out / "lscpu.txt").write_text(lscpu + "\n")
    machine_errors = rp._validate_machine(lscpu, None, require_i9=not smoke)
    if machine_errors:
        raise ValueError("; ".join(machine_errors))
    host = fa.check_host_i9(out, require_i9=not smoke)
    with tempfile.TemporaryDirectory(prefix="a6a-v2-screen-") as temp:
        tmp = Path(temp)
        sources = rp.materialize_sources(tmp, ROOT, {"candidate": CANDIDATE, "base": BASE})
        if not rp.prepare_text_pin(sources["candidate"], ROOT):
            raise ValueError("cannot materialize registered text source")
        bins = {}
        toolchains = {}
        for label, source in sources.items():
            toolchains[label] = fa.output("rustc", "-V", cwd=source)
            if not smoke and not toolchains[label].startswith("rustc 1.99.1 "):
                raise ValueError(f"wrong registered toolchain: {toolchains[label]}")
            cmd = ["cargo", "build", "--release", "--locked", "--jobs", "4", "--example", "ab"]
            if label == "candidate":
                cmd += ["--example", "windows"]
            subprocess.run(
                cmd,
                cwd=source,
                check=True,
                env={**os.environ, "CARGO_TARGET_DIR": str(source / "target")},
            )
            bins[label] = source / "target/release/examples/ab"
        if toolchains["candidate"] != toolchains["base"]:
            raise ValueError("toolchains differ")
        fa.save(
            out / "builds.json",
            {
                label: {
                    "commit": CANDIDATE if label == "candidate" else BASE,
                    "toolchain": toolchains[label],
                    "sha256": fa.sha256_file(binary),
                }
                for label, binary in bins.items()
            },
        )
        facts = json.loads(fa.output(str(bins["candidate"]), "env", "--facts"))
        fa.save(out / "env.json", facts)
        if not smoke:
            fa.check_no_quota(facts)
        files = {}
        if smoke:
            for corpus in PRIMARY + GUARDS:
                files[corpus] = tmp / (corpus + ".bz2")
                files[corpus].write_bytes(bz2.compress((corpus.encode() + bytes(range(256))) * 256))
            text_source = "SMOKE synthetic 64 KiB, not registered corpora"
        else:
            gen = tmp / "corpora"
            gen.mkdir()
            text_source = rp.generate_corpora(bins["candidate"], gen, out)
            if not text_source.startswith("pinned "):
                raise ValueError(f"text generator did not use its pin: {text_source}")
            files = {c: gen / (c + ".bz2") for c in ("text",) + GUARDS}
            files["wikidata"] = fa.materialize_wikidata_x4(
                tmp,
                sources["candidate"] / "target/release/examples/windows",
                root=ROOT,
            )
        refs = {c: fa.reference(path) for c, path in files.items()}
        parity(out, bins, files, refs, smoke)
        fa.save(
            out / "inputs.json",
            {
                c: {**refs[c], "compressed_sha256": fa.sha256_file(path)}
                for c, path in files.items()
            },
        )
        (out / "text-source.txt").write_text(text_source + "\n")
        for corpora, threads in (
            (PRIMARY, (1, 2) if smoke else THREADS),
            (GUARDS, (1, 2) if smoke else GUARD_THREADS),
        ):
            subprocess.run(
                [
                    str(bins["candidate"]),
                    "run",
                    str(out / "runs.jsonl"),
                    "--arms",
                    f"mibz2,mibz2@{bins['base']}",
                    "--threads",
                    ",".join(map(str, threads)),
                    "--rounds",
                    str(2 if smoke else ROUNDS),
                    "--settle",
                    "0" if smoke else SETTLE,
                    "--max-busy",
                    "100" if smoke else "1.5",
                    "--spread",
                    "--pin",
                    str(host["pin_cpu"]),
                    *map(str, (files[c] for c in corpora)),
                ],
                check=True,
            )
        result = judge(read_rows(out / "runs.jsonl"), refs, smoke)
        fa.save(out / "verdict.json", result)
        (out / "outcome.txt").write_text(result["verdict"] + "\n")
        print(json.dumps(result, indent=2))
        return 0 if result["valid"] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("run", "judge"))
    parser.add_argument("directory", type=Path)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    if args.action == "judge":
        result = judge(
            read_rows(args.directory / "runs.jsonl"),
            json.loads((args.directory / "inputs.json").read_text()),
            args.smoke,
        )
        print(json.dumps(result, indent=2))
        return 0 if result["valid"] else 1
    # Acquire the output directory before the failure handler: a refused reuse must
    # never overwrite an earlier attempt's outcome.
    args.directory = args.directory.resolve()
    args.directory.mkdir(parents=True, exist_ok=False)
    try:
        return run(args.directory, args.smoke)
    except (
        ValueError,
        subprocess.SubprocessError,
        OSError,
        fa.InvalidRun,
        rp.PreflightError,
    ) as exc:
        if args.directory.exists():
            (args.directory / "outcome.txt").write_text(f"VOID: {exc}\n")
        raise


if __name__ == "__main__":
    raise SystemExit(main())
