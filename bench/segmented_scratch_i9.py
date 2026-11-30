"""Run the frozen physical i9 memory-gain test of the segmented scratch arena, or rescore it."""

import argparse
import json
import os
from pathlib import Path
import random
import statistics
import subprocess
import tempfile

from forward_adopt_rescue import (
    InvalidRun,
    check_baseline_env,
    check_host_i9,
    check_no_quota,
    materialize_wikidata_x4,
    reference,
    save,
    sha256_file,
)
from mtf_fold import paired_ratio_ci
from pinned_trim_cliffs import command, validate_output

ROOT = Path(__file__).resolve().parents[1]
REGISTRATION = ROOT / "docs/journal/2026-11-30-segmented-scratch-rescue/registration.md"
BASE = "a176654b8c45a3b6c811d9f7d4dea962987cd507"
ROUNDS = 16
OWNED = {"src/bwt.rs", "src/runs.rs", "src/coop.rs", "src/trace.rs", "src/parallel.rs"}
PRIMARY = ("text", "wikidata")
SECONDARY = ("records", "random", "pattern", "runs", "onebyte")
CELLS = [(c, t) for c in PRIMARY for t in (1, 4, 8, 10)] + [
    (c, t) for c in SECONDARY for t in (1, 8)
]
GAIN_CELLS = (("text", 1), ("text", 8))
DECODER_INPUTS = (
    "src",
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "examples",
    ".cargo",
    "rust-toolchain.toml",
)
THP = (
    "/sys/kernel/mm/transparent_hugepage/enabled",
    "/sys/kernel/mm/transparent_hugepage/defrag",
    "/sys/kernel/mm/transparent_hugepage/khugepaged/defrag",
    "/sys/kernel/mm/transparent_hugepage/khugepaged/max_ptes_none",
)


def check_allocator_env(env=None):
    """Record THP and glibc; refuse a tuned allocator (registration: default glibc malloc)."""
    cur = os.environ if env is None else env
    tuned = sorted(k for k in cur if k == "GLIBC_TUNABLES" or k.startswith("MALLOC_"))
    if tuned:
        raise InvalidRun(f"allocator tuned by environment: {tuned}")
    facts = {"glibc": os.confstr("CS_GNU_LIBC_VERSION")}
    for path in THP:
        try:
            facts[path] = Path(path).read_text().strip()
        except OSError as exc:
            facts[path] = f"unreadable: {exc}"
    return facts


def check_inputs(changed):
    paths = {p for p in changed.splitlines() if p}
    if not paths or not paths <= OWNED:
        raise InvalidRun(f"unexpected decoder inputs: {sorted(paths)}")


def build(tmp, out, base_ref):
    if base_ref != BASE:
        raise InvalidRun(f"registered base is {BASE}")
    head = command("git", "rev-parse", "HEAD")
    remote = command("git", "remote", "get-url", "origin")
    src = tmp / "source"
    subprocess.run(["git", "init", "-q", src], check=True)
    command("git", "fetch", "--depth=128", "--no-tags", remote, head, cwd=src)
    command("git", "merge-base", "--is-ancestor", base_ref, head, cwd=src)
    check_inputs(
        command("git", "diff", "--name-only", base_ref, head, "--", *DECODER_INPUTS, cwd=src)
    )
    toolchain = command("rustc", "--version")
    if not toolchain.startswith("rustc 1.99.1 "):
        raise InvalidRun(f"unexpected compiler: {toolchain}")
    save(out / "versions.json", {"base": base_ref, "head": head, "rustc": toolchain})
    bins = {}
    for arm, rev in [("base", base_ref), ("head", head)]:
        command("git", "checkout", "-q", "--detach", rev, cwd=src)
        target = tmp / arm
        env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
        command(
            "cargo",
            "build",
            "--release",
            "--locked",
            "--example",
            "ab",
            "--example",
            "windows",
            cwd=src,
            env=env,
        )
        bins[arm] = target / "release/examples/ab"
    hashes = {arm: sha256_file(path) for arm, path in bins.items()}
    if hashes["base"] == hashes["head"]:
        raise InvalidRun("identical binaries")
    save(out / "binaries.json", hashes)
    return bins


def score(rows, refs):
    pairs = {}
    for row in rows:
        cell = row["corpus"], row["threads"]
        rd, arm = row["round"], row["variant"]
        if cell not in CELLS or rd not in range(ROUNDS) or arm not in ("base", "head"):
            raise InvalidRun("unexpected sample")
        if row["position"] != ((rd % 2) if arm == "base" else (1 - rd % 2)):
            raise InvalidRun("incorrect order")
        key = cell, rd, arm
        if key in pairs:
            raise InvalidRun("duplicate sample")
        validate_output(row, refs[cell[0]])
        pairs[key] = row
    if len(pairs) != len(CELLS) * ROUNDS * 2:
        raise InvalidRun("incomplete sample")
    cells, gates = {}, {}
    for cell in CELLS:
        corpus, threads = cell
        name = f"{corpus}/{threads}"
        base, head = ([pairs[cell, rd, arm] for rd in range(ROUNDS)] for arm in ("base", "head"))
        walls = [[r["wall"] for r in arm] for arm in (base, head)]
        rss = [[r["rss_kb"] for r in arm] for arm in (base, head)]
        wall = paired_ratio_ci(walls[1], walls[0])
        mem = paired_ratio_ci(rss[1], rss[0])
        cells[name] = {
            "wall_ratio_ci": list(wall),
            "wall_medians": list(map(statistics.median, walls)),
            "rss_ratio_ci": list(mem),
            "rss_medians_kib": list(map(statistics.median, rss)),
        }
        if corpus in PRIMARY:
            gates[f"{name} no primary wall loss"] = not wall[1] > 1.000
        else:
            gates[f"{name} secondary wall <= 1.050"] = wall[0] <= 1.050
        gates[f"{name} rss <= 1.100"] = mem[0] <= 1.100
    gates["text/1 or text/8 rss interval below 0.900"] = any(
        cells[f"{c}/{t}"]["rss_ratio_ci"][2] < 0.900 for c, t in GAIN_CELLS
    )
    return {"verdict": "PASS" if all(gates.values()) else "STOP", "gates": gates, "cells": cells}


def run(out, tmp, base_ref):
    check_baseline_env()
    save(out / "allocator.json", check_allocator_env())
    host = check_host_i9(out)
    all_cpus = ",".join(map(str, host["cpus_allowed"]))
    (out / "registration.md").write_bytes(REGISTRATION.read_bytes())
    bins = build(tmp, out, base_ref)
    facts = json.loads(command(bins["head"], "env", "--facts"))
    check_no_quota(facts)
    save(out / "env.json", facts)
    generated = tmp / "guards"
    command(bins["base"], "gen", generated, "8")
    inputs = {c: generated / f"{c}.bz2" for c in ("text", *SECONDARY)}
    inputs["wikidata"] = materialize_wikidata_x4(tmp, bins["base"].with_name("windows"))
    refs = {name: reference(path) for name, path in inputs.items()}
    with (out / "parity.jsonl").open("x") as log:
        for corpus, threads in CELLS:
            for arm, binary in bins.items():
                raw = command(
                    binary,
                    "child",
                    "mibz2",
                    str(threads),
                    inputs[corpus],
                    env={**os.environ, "AB_SHA256": "1"},
                )
                r = json.loads(raw)
                ref = refs[corpus]
                if r.get("err") or r.get("sha256") != ref["sha256"] or r.get("out") != ref["out"]:
                    raise InvalidRun(f"parity failed at {arm} {corpus} {threads}")
                if not r.get("hash") or ref.setdefault("hash", r["hash"]) != r["hash"]:
                    raise InvalidRun("inconsistent parity hash")
                print(json.dumps([corpus, threads, arm, r]), file=log)
    save(out / "references.json", refs)
    with (out / "runs.jsonl").open("x", buffering=1) as log:
        for rd in range(ROUNDS):
            order = list(CELLS)
            random.Random(3011 + rd * 9973).shuffle(order)
            for corpus, threads in order:
                arms = ("base", "head") if rd % 2 == 0 else ("head", "base")
                for position, arm in enumerate(arms):
                    result = tmp / "sample.jsonl"
                    result.unlink(missing_ok=True)
                    requested = "mibz2" if arm == "head" else f"mibz2@{bins['base']}"
                    command(
                        bins["head"],
                        "run",
                        result,
                        "--arms",
                        requested,
                        "--threads",
                        str(threads),
                        "--rounds",
                        "1",
                        "--prespin-ms",
                        "100",
                        "--settle",
                        "2",
                        "--max-busy",
                        "1.5",
                        "--machine-state",
                        "--unpinned",
                        inputs[corpus],
                        env={**os.environ, "AB_MACHINE_STATE": "1"},
                    )
                    row = json.loads(result.read_text())
                    if (row.get("arm"), row.get("threads"), row.get("cpus")) != (
                        requested,
                        threads,
                        all_cpus,
                    ):
                        raise InvalidRun("unexpected child")
                    validate_output(row, refs[corpus])
                    row.update(corpus=corpus, variant=arm, round=rd, position=position)
                    print(json.dumps(row), file=log)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["run", "score"])
    parser.add_argument("out", type=Path)
    parser.add_argument("--base-ref")
    args = parser.parse_args()
    if args.action == "run":
        with tempfile.TemporaryDirectory() as tmp:
            run(args.out, Path(tmp), args.base_ref)
    rows = [json.loads(line) for line in (args.out / "runs.jsonl").read_text().splitlines()]
    summary = score(rows, json.loads((args.out / "references.json").read_text()))
    save(args.out / "summary.json", summary)
    (args.out / "outcome.txt").write_text(summary["verdict"] + "\n")


if __name__ == "__main__":
    main()
