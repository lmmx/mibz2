#!/usr/bin/env python3
"""The physical recalibration of the performance model (`bench-recalibrate-model-i9`; README.md).

    measure.py TARGET REFERENCE MODES [--out DIR] [--rounds N]

Builds each release from its tag, unmodified but for the driver among its examples, and takes:

1. the walls of the calibration file, not sampled;
2. the same calls under `perf record`: the processor clock, then hardware events, none sharing a
   counter with another;
3. the prices those give, and from them and the held-out files' counts the held-out walls. These are
   written to `predictions.json` before a held-out file is timed;
4. the held-out walls.

REFERENCE (0.5.33: `reference-stages.json`) is sampled on the calibration file only: its stages were
measured there by counters inside the decoder, so it says whether the sampling divides a release rightly.

It decides nothing in production.
"""

from __future__ import annotations

import argparse
import datetime
import gzip
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
import attribute  # noqa: E402
import model  # noqa: E402

TOOLCHAIN = "1.99.1"  # the counter's, and that of a release that names none
MACHINE = "i9-10900K"
PLAN = json.loads((HERE / "plan.json").read_text())
HZ = 4000
# None shares a counter: with SMT on a core has four general ones, and cycles and instructions
# have their own. The first pass needs no hardware counter.
PASSES = {
    "clock": ["cpu-clock"],
    "core": ["cycles", "instructions", "branches", "branch-misses"],
    "slots-a": ["cycles", "topdown-slots-retired", "topdown-fetch-bubbles"],
    "slots-b": ["cycles", "topdown-slots-issued", "topdown-recovery-bubbles"],
}
# The reference answers one question, by its cycles
REFERENCE_PASSES = ("clock", "core")


def sh(*args, **kw) -> str:
    return subprocess.run([str(a) for a in args], check=True, text=True, stdout=subprocess.PIPE, **kw).stdout


def sha256(path: Path) -> str:
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def commit_of(tag: str) -> str:
    r = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--verify", "-q", f"{tag}^{{commit}}"], capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"{tag} is not here: git fetch origin tag {tag}")
    return r.stdout.strip()


def toolchain_of(tag: str) -> str:
    r = subprocess.run(["git", "-C", str(ROOT), "show", f"{tag}:rust-toolchain.toml"], capture_output=True, text=True)
    m = re.search(r'channel\s*=\s*"([^"]+)"', r.stdout)
    return m.group(1) if m else TOOLCHAIN


def build(tag: str, work: Path, flags: str = "") -> Path:
    """The release's tree at its tag with the driver built in it. Its `src/` must be the tag's."""
    tree = work / tag
    if not tree.is_dir():
        sh("git", "-C", ROOT, "worktree", "add", "-q", "--detach", tree, tag)
    shutil.copy2(HERE / "driver.rs", tree / "examples/recal_driver.rs")
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env["RUSTUP_TOOLCHAIN"] = toolchain_of(tag)
    if flags:
        env["RUSTFLAGS"] = flags
    subprocess.run(["cargo", "build", "-q", "--release", "--example", "recal_driver"], cwd=tree, env=env, check=True)
    changed = sh("git", "-C", tree, "status", "--porcelain", "--", "src", "Cargo.toml", "build.rs", ".cargo")
    if changed:
        raise SystemExit(f"{tag}: the built tree is not the release's: {changed}")
    return tree


def exe(tree: Path) -> Path:
    return tree / "target/release/examples/recal_driver"


def bench_data(path: str, into: Path = ROOT) -> None:
    """A folder or file of the `bench-data` branch, put at the same place in the checkout (git ignores it) or `into`."""
    subprocess.run(["git", "-C", str(ROOT), "fetch", "-q", "origin", "bench-data:refs/remotes/origin/bench-data"], check=True)
    # by its commit's full name, which tells the recipe's check that this is not the commit under test
    commit = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "origin/bench-data^{commit}"], check=True, capture_output=True, text=True).stdout.strip()
    tar = subprocess.run(["git", "-C", str(ROOT), "archive", commit, str(path)], check=True, stdout=subprocess.PIPE).stdout
    subprocess.run(["tar", "-x", "-C", str(into)], input=tar, check=True)


def windows_example() -> Path:
    exe = ROOT / "target/release/examples/windows"
    if not exe.is_file():
        subprocess.run(["cargo", "build", "-q", "--release", "--example", "windows"], cwd=ROOT, check=True)
    return exe


def wikidata(work: Path) -> bytes:
    """bench/wikidata.json's corpus, built from its windows as the other recipes build it."""
    path = work / "wikidata.bz2"
    if not path.is_file():
        spec = ROOT / "bench/wikidata.json"
        folder = json.loads(spec.read_text())["windows_dir"]
        folder = work / folder  # not the checkout's own copy, which the recipe's check would count as an input
        if not list(folder.glob("*.bin")):
            bench_data(folder.relative_to(work), work)
        sh(sys.executable, "bench/wikidata.py", "fetch", spec, folder, cwd=ROOT)
        sh(sys.executable, "bench/wikidata.py", "build", spec, folder, windows_example(), path, cwd=ROOT)
    return path.read_bytes()


def corpora(work: Path, names=tuple(PLAN["files"])) -> dict[str, Path]:
    """The calibration and held-out files, made from pinned data and checked."""
    out = {}
    work.mkdir(parents=True, exist_ok=True)
    for name in names:
        f = PLAN["files"][name]
        path = work / f"{name}.bz2"
        if not (path.is_file() and sha256(path) == f["sha256"]):
            if "copies" in f:
                path.write_bytes(wikidata(work) * f["copies"])
            else:
                chunk = ROOT / f["chunk"]
                if not chunk.is_file():
                    bench_data(f["chunk"])
                sh(windows_example(), work / "cut", chunk)
                (work / "cut" / f"{chunk.stem}.blocks.bz2").replace(path)
            if sha256(path) != f["sha256"]:
                raise SystemExit(f"{path}: not the file plan.json pins")
        out[name] = path
    return out


def count(work: Path, files: dict[str, Path]) -> dict[str, dict[str, int]]:
    """Each file's input counts (counts.rs), summed over its blocks."""
    prog = work / "counts"
    subprocess.run(["rustc", f"+{TOOLCHAIN}", "-O", "-o", prog, HERE / "counts.rs"], check=True)
    return {name: model.sum_counts(sh(prog, path), path.stat().st_size) for name, path in files.items()}


def reference_modes(modes: list[str]) -> list[str]:
    """The routes the reference is sampled on: those measured that it has counters for, or all of them if
    none is, since the sampling is tested in every run."""
    return [m for m in PLAN["reference_modes"] if m in modes] or list(PLAN["reference_modes"])


def perf_can(perf: str, event: str) -> bool:
    r = subprocess.run([perf, "stat", "-e", event, "true"], capture_output=True, text=True)
    return r.returncode == 0 and "<not supported>" not in r.stderr and "<not counted>" not in r.stderr


class Runner:
    def __init__(self, out: Path, files: dict[str, Path], perf: str | None, settle: float):
        self.out, self.files, self.perf, self.settle = out, files, perf, settle
        self.rows = gzip.open(out / "samples.jsonl.gz", "wt")
        self.walls = open(out / "walls.jsonl", "w")

    def command(self, tree: Path, mode: str, file: str) -> list[str]:
        m = PLAN["modes"][mode]
        f = PLAN["files"][file]
        return [str(exe(tree)), str(self.files[file]), m["entry"], str(m["threads"]), str(PLAN["calls"][mode]), str(f["out"])]

    def check(self, text: str, file: str) -> list[tuple[int, int, float]]:
        rows = [json.loads(x) for x in text.splitlines() if x.startswith("{")]
        want = PLAN["files"][file]["hash"]
        if not rows or any(r["hash"] != want for r in rows):
            raise SystemExit(f"VOID: {file}: the output is not the pinned one")
        return attribute.windows(text.splitlines())

    def wall(self, tag: str, tree: Path, mode: str, file: str, round_: int) -> None:
        time.sleep(self.settle)
        calls = self.check(sh(*self.command(tree, mode, file)), file)
        self.walls.write(json.dumps({"release": tag, "mode": mode, "file": file, "round": round_,
                                     "t0": calls[0][0], "ms": [c[2] for c in calls]}) + "\n")
        self.walls.flush()

    def sample(self, tag: str, binary: attribute.Binary, tree: Path, mode: str, file: str, round_: int, name: str, events: list[str]) -> None:
        time.sleep(self.settle)
        data = self.out / "perf.data"
        select = [x for e in events for x in ("-e", e)]
        text = sh(self.perf, "record", "-q", *select, "-F", HZ, "-k", "CLOCK_MONOTONIC", "-g", "-o", data, "--", *self.command(tree, mode, file))
        calls = self.check(text, file)
        binary.maps.clear()
        binary.libc.clear()
        with subprocess.Popen([self.perf, "script", "-i", str(data), "--ns", "--show-mmap-events", "--show-lost-events", "-F", "comm,tid,time,period,event,ip"],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True) as p:
            got = attribute.samples(p.stdout, binary, calls)
        if p.returncode:
            raise SystemExit(f"perf script failed on {tag} {mode} {name}")
        data.unlink()
        if got["user_only"]:
            raise SystemExit(f"VOID: perf sampled user code only ({', '.join(got['user_only'])}): /proc/sys/kernel/perf_event_paranoid must be 1 or less")
        self.rows.write(json.dumps({
            "release": tag, "mode": mode, "file": file, "round": round_, "pass": name,
            "ms": [c[2] for c in calls], "samples": got["samples"], "lost": got["lost"],
            "cells": [[*k, v] for k, v in sorted(got["cells"].items(), key=str)],
            "places": [[e, hex(a) if a >= 0 else "libc", k, v] for (e, a, k), v in sorted(got["places"].items(), key=str)],
        }) + "\n")
        self.rows.flush()


def machine() -> dict:
    def read(p):
        try:
            return Path(p).read_text().strip()
        except OSError:
            return None
    cpu = re.search(r"model name\s*:\s*(.*)", Path("/proc/cpuinfo").read_text())
    return {
        "cpu": cpu.group(1) if cpu else None,
        "cpus_allowed": len(os.sched_getaffinity(0)),
        "kernel": os.uname().release,
        "governor": read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"),
        "smt": read("/sys/devices/system/cpu/smt/active"),
        "thp": read("/sys/kernel/mm/transparent_hugepage/enabled"),
        "perf_event_paranoid": read("/proc/sys/kernel/perf_event_paranoid"),
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("target")
    ap.add_argument("reference")
    ap.add_argument("modes", help="+-separated, or `all`")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--work", type=Path, default=ROOT / "target/recalibrate-model")
    ap.add_argument("--rounds", type=int, default=PLAN["rounds"])
    ap.add_argument("--settle", type=float, default=PLAN["settle_s"])
    ap.add_argument("--rehearse", action="store_true", help="go on without hardware counters")
    ap.add_argument("--perf", default=shutil.which("perf"))
    args = ap.parse_args()
    modes = list(PLAN["modes"]) if args.modes == "all" else args.modes.split("+")
    if unknown := set(modes) - set(PLAN["modes"]):
        raise SystemExit(f"no such mode: {sorted(unknown)}")
    if not args.perf or not perf_can(args.perf, "cpu-clock"):
        raise SystemExit("VOID: perf cannot sample cpu-clock here")
    out, work = args.out, args.work
    out.mkdir(parents=True, exist_ok=True)

    trees = {tag: build(tag, work / "trees") for tag in dict.fromkeys((args.target, args.reference))}
    files = corpora(work / "corpora")
    counts = count(work, files)
    (out / "counts.json").write_text(json.dumps(counts, indent=1) + "\n")
    if counts != {k: f["counts"] for k, f in PLAN["files"].items()}:
        raise SystemExit("VOID: the files' counts are not plan.json's")
    passes, absent = {}, []
    for name, events in PASSES.items():
        missing = [e for e in events if not perf_can(args.perf, e)]
        absent += [f"{name}: {e}" for e in missing]
        if not missing:
            passes[name] = events
    if absent:
        print("not counted here:", "; ".join(absent), flush=True)
        if not args.rehearse:
            raise SystemExit("VOID: the hardware counters are not all here, and such a run cannot be published (--rehearse runs it anyway)")
    meta = {
        "schema": 1,
        "target": args.target, "target_commit": commit_of(args.target),
        "reference": args.reference, "reference_commit": commit_of(args.reference),
        "recipe_commit": sh("git", "-C", ROOT, "rev-parse", "HEAD").strip(),
        "started": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "modes": modes, "rounds": args.rounds, "hz": HZ, "passes": passes, "absent": absent,
        "machine": machine(), "perf": sh(args.perf, "--version").strip(),
        "rustc": {t: sh("rustc", f"+{toolchain_of(t)}", "-V").strip() for t in trees},
        "binaries": {t: sha256(exe(tree)) for t, tree in trees.items()},
        "plan_sha256": sha256(HERE / "plan.json"), "stages_sha256": sha256(HERE / "stages.py"),
    }
    (out / "run.json").write_text(json.dumps(meta, indent=1) + "\n")

    run = Runner(out, files, args.perf, args.settle)
    binaries = {t: attribute.Binary(exe(tree), tree.resolve()) for t, tree in trees.items()}
    for r in range(args.rounds):
        jobs = [(args.target, m, p) for m in modes for p in ("wall", *passes)]
        if r < PLAN["reference_rounds"]:
            jobs += [(args.reference, m, p) for m in reference_modes(modes) for p in passes if p in REFERENCE_PASSES]
        jobs = jobs[r % len(jobs):] + jobs[: r % len(jobs)]
        for tag, mode, name in jobs if r % 2 == 0 else reversed(jobs):
            file = PLAN["modes"][mode]["calibrate"]
            if name == "wall":
                run.wall(tag, trees[tag], mode, file, r)
            else:
                run.sample(tag, binaries[tag], trees[tag], mode, file, r, name, passes[name])
        print(f"calibration round {r + 1} of {args.rounds} done", flush=True)
    run.rows.close()
    for tag, b in binaries.items():
        with gzip.open(out / f"addresses-{tag}.tsv.gz", "wt") as f:
            for a, (stage, file, fn) in sorted(b.stage_of.items()):
                f.write(f"{a:#x}\t{stage}\t{file or ''}\t{fn}\n")

    # The prediction is on disk before a held-out file is timed: the walls' own clock shows it
    calibration = model.calibrate(out)
    predictions = model.predict(calibration, counts, PLAN)
    predictions["written_at_monotonic_ns"] = time.monotonic_ns()
    (out / "predictions.json").write_text(json.dumps(predictions, indent=1) + "\n")
    print("predictions.json", sha256(out / "predictions.json"), flush=True)
    held = [(m, f) for m in modes for f in PLAN["modes"][m]["held_out"]]
    for r in range(args.rounds):
        turn = held[r % len(held):] + held[: r % len(held)]
        for mode, file in turn:
            run.wall(args.target, trees[args.target], mode, file, r)
    run.walls.close()
    (out / "calibration.json").write_text(json.dumps(calibration, indent=1) + "\n")
    validation = model.validate(out, calibration, predictions)
    (out / "validation.json").write_text(json.dumps(validation, indent=1) + "\n")
    text = model.report(calibration, validation)
    (out / "report.txt").write_text(text)
    print(text)
    (out / "outcome.txt").write_text(model.outcome(calibration, validation) + "\n")


if __name__ == "__main__":
    main()
