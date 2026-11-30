"""Run the frozen physical i9 7/9-thread adoption test or rescore its archived observations."""

import argparse
import json
import math
import os
from pathlib import Path
import random
import shutil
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
from mtf_fold import paired_ratio_ci, topology

ROOT = Path(__file__).resolve().parents[1]
REGISTRATION = ROOT / "docs/journal/2026-11-30-pinned-trim-cliffs/registration.md"
BASE = "4447cfa6b40af25eb39ff0640585823289253f5c"
ROUNDS = 12
GUARDS = ("text", "records", "random")
CELLS = (
    [("wikidata", "pinned", t) for t in (4, 5, 6, 7, 8, 9, 10)]
    + [("wikidata", "unpinned", t) for t in (4, 7, 8, 9, 10, 12, 16, 20)]
    + [(corpus, "pinned", t) for corpus in GUARDS for t in (7, 9)]
)


def command(*args, cwd=ROOT, env=None):
    return subprocess.check_output(args, cwd=cwd, env=env, text=True).strip()


def check_dispatch(tables):
    keys = {(a, t) for _, a, t in CELLS}
    if not keys <= tables["base"].keys() or tables["base"].keys() != tables["head"].keys():
        raise InvalidRun("missing dispatch observations")
    changed = {k for k in tables["base"] if tables["base"][k] != tables["head"][k]}
    if changed != {("pinned", 7), ("pinned", 9)}:
        raise InvalidRun(f"unexpected dispatch differences: {changed}")
    for t, n, old_kernel in [(7, 6, "eager"), (9, 7, "lazy")]:
        key = ("pinned", t)
        if tables["base"][key] != [f"Workers({t})", str(t), str(4 * t), old_kernel]:
            raise InvalidRun(f"unexpected base dispatch at {t}")
        if tables["head"][key] != [f"Workers({t})", str(n), str(4 * n), "lazy"]:
            raise InvalidRun(f"unexpected candidate dispatch at {t}")


def spread_mask(cores, threads):
    return ",".join(str(core[0]) for core in cores[:threads])


def build(tmp, out, base_ref, cores):
    if base_ref != BASE:
        raise InvalidRun(f"registered base is {BASE}")
    head = command("git", "rev-parse", "HEAD")
    remote = command("git", "remote", "get-url", "origin")
    src = tmp / "source"
    subprocess.run(["git", "init", "-q", src], check=True)
    # Work even when the workstation checked out only the ready tag at depth one.
    command("git", "fetch", "--depth=128", "--no-tags", remote, head, cwd=src)
    command("git", "merge-base", "--is-ancestor", base_ref, head, cwd=src)
    diff = command(
        "git",
        "diff",
        "--name-only",
        base_ref,
        head,
        "--",
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "examples",
        ".cargo",
        "rust-toolchain.toml",
        cwd=src,
    )
    if diff != "src/parallel.rs":
        raise InvalidRun(f"unexpected decoder inputs: {diff}")
    toolchain = command("rustc", "--version")
    if not toolchain.startswith("rustc 1.99.1 "):
        raise InvalidRun(f"unexpected compiler: {toolchain}")
    save(out / "versions.json", {"base": base_ref, "head": head, "rustc": toolchain})
    tables, bins = {}, {}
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
        probe = src / "tests/pinned_trim_dispatch.rs"
        shutil.copyfile(ROOT / "tests/pinned_trim_dispatch.rs", probe)
        command(
            "cargo",
            "test",
            "--release",
            "--locked",
            "--test",
            "pinned_trim_dispatch",
            "--no-run",
            cwd=src,
            env=env,
        )
        tables[arm] = {}
        with (out / f"dispatch-{arm}.txt").open("x") as log:
            for affinity, threads in sorted({(a, t) for _, a, t in CELLS}):
                mask = spread_mask(cores, threads) if affinity == "pinned" else "all"
                prefix = ["taskset", "-c", mask] if affinity == "pinned" else []
                output = command(
                    *prefix,
                    "cargo",
                    "test",
                    "--release",
                    "--locked",
                    "--test",
                    "pinned_trim_dispatch",
                    "--",
                    "--ignored",
                    "--exact",
                    "pinned_trim_dispatch",
                    "--nocapture",
                    cwd=src,
                    env={**env, "MIBZ2_PROBE_THREADS": str(threads)},
                )
                print(f"{affinity} {threads} cpus={mask}\n{output}", file=log)
                routes = [
                    line.split()[1:] for line in output.splitlines() if line.startswith("dispatch ")
                ]
                if len(routes) != 1 or len(routes[0]) != 4:
                    raise InvalidRun(
                        f"expected one dispatch observation at {arm} {affinity} {threads}"
                    )
                tables[arm][affinity, threads] = routes[0]
        if arm == "base":
            probe.unlink()
    check_dispatch(tables)
    hashes = {arm: sha256_file(path) for arm, path in bins.items()}
    if hashes["base"] == hashes["head"]:
        raise InvalidRun("identical binaries")
    save(out / "binaries.json", hashes)
    return bins


def validate_output(row, ref):
    if row.get("err") or row.get("out") != ref["out"] or not row.get("hash"):
        raise InvalidRun("invalid decode or output length")
    if row.get("hash") != ref["hash"]:
        raise InvalidRun("timed bytes differ from parity")
    if row.get("termination") != "success":
        raise InvalidRun("timed child did not terminate successfully")
    if not all(math.isfinite(row[k]) and row[k] > 0 for k in ("wall", "rss_kb")):
        raise InvalidRun("invalid wall or peak RSS")


def score(rows, refs):
    pairs = {}
    for row in rows:
        cell = row["corpus"], row["affinity"], row["threads"]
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
        corpus, affinity, threads = cell
        name = f"{corpus}/{affinity}/{threads}"
        base, head = ([pairs[cell, rd, arm] for rd in range(ROUNDS)] for arm in ("base", "head"))
        walls = [[r["wall"] for r in arm] for arm in (base, head)]
        wall, lo, hi = paired_ratio_ci(walls[1], walls[0])
        rss = [statistics.median(r["rss_kb"] for r in arm) for arm in (base, head)]
        ratio = rss[1] / rss[0]
        cells[name] = {
            "wall_ratio_ci": [wall, lo, hi],
            "wall_medians": list(map(statistics.median, walls)),
            "rss_medians_kib": rss,
            "rss_ratio": ratio,
        }
        if affinity == "pinned" and threads in (7, 9):
            if corpus == "wikidata":
                max_wall, max_rss = (0.75, 0.45) if threads == 7 else (1.02, 0.92)
                gates[name] = wall <= max_wall and ratio <= max_rss
            else:
                gates[name] = ratio <= 1.05 and not (wall > 1.03 and lo > 1)
    gates["7T faster than 6T"] = (
        cells["wikidata/pinned/7"]["wall_medians"][1]
        < cells["wikidata/pinned/6"]["wall_medians"][1]
    )
    return {"verdict": "PASS" if all(gates.values()) else "STOP", "gates": gates, "cells": cells}


def run(out, tmp, base_ref):
    check_baseline_env()
    check_host_i9(out)
    cores = topology(str(out / "lscpu-e.txt"))
    if any(len(core) != 2 for core in cores):
        raise InvalidRun("two logical CPUs per physical core required")
    shutil.copyfile(REGISTRATION, out / "registration.md")
    bins = build(tmp, out, base_ref, cores)
    facts = json.loads(command(bins["head"], "env", "--facts"))
    check_no_quota(facts)
    save(out / "env.json", facts)
    generated = tmp / "guards"
    command(bins["base"], "gen", generated, "8")
    inputs = {c: generated / f"{c}.bz2" for c in GUARDS}
    inputs["wikidata"] = materialize_wikidata_x4(tmp, bins["base"].with_name("windows"))
    refs = {name: reference(path) for name, path in inputs.items()}
    with (out / "parity.jsonl").open("x") as log:
        for corpus, affinity, threads in CELLS:
            mask = spread_mask(cores, threads)
            prefix = ["taskset", "-c", mask] if affinity == "pinned" else []
            for arm, binary in bins.items():
                raw = command(
                    *prefix,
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
                    raise InvalidRun(f"parity failed at {arm} {corpus} {affinity} {threads}")
                if not r.get("hash") or ref.setdefault("hash", r["hash"]) != r["hash"]:
                    raise InvalidRun("inconsistent parity hash")
                print(json.dumps([corpus, affinity, threads, arm, r]), file=log)
    save(out / "references.json", refs)
    with (out / "runs.jsonl").open("x", buffering=1) as log:
        for rd in range(ROUNDS):
            order = list(CELLS)
            random.Random(1210 + rd * 9973).shuffle(order)
            for corpus, affinity, threads in order:
                arms = ("base", "head") if rd % 2 == 0 else ("head", "base")
                for position, arm in enumerate(arms):
                    result = tmp / "sample.jsonl"
                    result.unlink(missing_ok=True)
                    requested = "mibz2" if arm == "head" else f"mibz2@{bins['base']}"
                    args = ["--spread"] if affinity == "pinned" else []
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
                        *args,
                        inputs[corpus],
                        env={**os.environ, "AB_MACHINE_STATE": "1"},
                    )
                    row = json.loads(result.read_text())
                    mask = spread_mask(cores, threads) if args else "all"
                    if (row.get("arm"), row.get("threads"), row.get("cpus")) != (
                        requested,
                        threads,
                        mask,
                    ):
                        raise InvalidRun("unexpected child")
                    validate_output(row, refs[corpus])
                    row.update(
                        corpus=corpus, affinity=affinity, variant=arm, round=rd, position=position
                    )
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
