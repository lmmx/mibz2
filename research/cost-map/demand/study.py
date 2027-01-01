#!/usr/bin/env python3
"""One prepared attempt. Dry mode runs real code but neither samples nor scores."""
from __future__ import annotations

import argparse
import gzip
import json
import math
import os
import random
import statistics
import subprocess
import time
from pathlib import Path

from prepare import DEVELOPMENT, BIN, FROZEN, HERE, ROOT, TREE, WORK, manifest, measure
from counters import ROUTE_FILES, Binary, HZ, PASSES, WORKERS, collect, profile
from release_account import residual, summary

ROUNDS = 6
PREDICTIONS = HERE / "frozen.json"
PLAN = measure.PLAN


def write(path, obj):
    with path.open("x") as f:
        json.dump(obj, f, indent=2, allow_nan=False)
        f.write("\n")


def cores():
    """One logical CPU per physical core for isolated inversions. Public APIs stay unpinned."""
    cpus = {}
    for i in sorted(os.sched_getaffinity(0)):
        topology = Path(f"/sys/devices/system/cpu/cpu{i}/topology")
        cpus.setdefault((topology / "thread_siblings_list").read_text(), i)
    return list(cpus.values())


def check_machine(machine):
    if ("i9-10900K" not in (machine["cpu"] or "") or machine["cpus_allowed"] != 20
            or machine["smt"] != "1" or len(cores()) != 10):
        raise ValueError("requires an unmasked i9-10900K with SMT. Use --dry elsewhere")
    info = Path("/proc/cpuinfo").read_text().split("\n\n")[0]
    fields = {k.strip(): v.strip() for k, v in (s.split(":", 1) for s in info.splitlines() if ":" in s)}
    if any(fields.get(k) != v for k, v in (("vendor_id", "GenuineIntel"), ("cpu family", "6"), ("model", "165"))):
        raise ValueError("raw events require GenuineIntel-6-A5")
    if "hypervisor" in info:
        raise ValueError("virtual PMU is not a physical calibration")


def preflight():
    """Group feasibility. Two programmable events per pass, plus fixed counters."""
    result = {}
    for name, events in PASSES.items():
        group = "{" + ",".join(events) + "}:u"
        proc = subprocess.run(["perf", "stat", "-x", ";", "--no-scale", "-e", group, "--",
                               "python3", "-c", "sum(range(3000000))"],
                              text=True, capture_output=True, check=True, env=dict(os.environ, LC_ALL="C"))
        rows = [s.split(";") for s in proc.stderr.splitlines() if s.count(";") >= 4]
        if len(rows) != len(events) or any(not r[0].strip().isdigit() or float(r[4]) < 99 for r in rows):
            raise ValueError(f"{name}: unavailable or multiplexed group: {proc.stderr}")
        result[name] = proc.stderr
    return result


def route(mode, key, calls):
    frozen = json.loads(PREDICTIONS.read_text())
    path = WORK / f"{key}.bz2"
    if key in frozen["files"]:
        f = frozen["files"][key]
        path = WORK / f"{key}.blocks.bz2"
    else:
        f = PLAN["files"][key]
        if key in DEVELOPMENT:
            path = WORK / f"{key}.blocks.bz2"
    cmd = [BIN / "recal_driver", path, mode, PLAN["modes"][mode]["threads"], calls, f["counts"]["out"]]

    def validate(text):
        rows = [json.loads(line) for line in text.splitlines()]
        if len(rows) != calls or any(r["call"] != i or r["hash"] != f["hash"] for i, r in enumerate(rows)):
            raise ValueError(f"{mode} {key}: wrong output or call count")
        return [(r["t0"], r["t1"], r["ms"]) for r in rows], None

    return cmd, validate


def kernel_work(workers, reps=16):
    expected = dict(blocks=24, records=1408399, m=2310769, letters=1283825, rows=21599601)
    return {k: n * workers * reps for k, n in expected.items()}


def kernel(name, workers, dry=False):
    reps = 1 if dry else 16
    cmd = [BIN / "kernel", WORK / "x1.bz2", name, workers, reps]
    if not dry:
        cmd = ["taskset", "-c", ",".join(map(str, cores()[:workers])), *cmd]

    def validate(text):
        r = json.loads(text)
        work = {k: r[k] for k in ("blocks", "records", "m", "letters", "rows")}
        if work != kernel_work(workers, reps):
            raise ValueError("different matched blocks")
        return [(r["t0"], r["t1"], r["ms"])], work

    return cmd, validate


def dry_run():
    for mode, key in ROUTE_FILES.values():
        cmd, validate = route(mode, key, 1)
        validate(measure.sh(*cmd))
    for name in ("open", "lazy"):
        for n in WORKERS:
            cmd, validate = kernel(name, n, dry=True)
            validate(measure.sh(*cmd))
    print("DRY: six route/input hashes and eight kernel runs checked. No physical measurement or score.")


def valid_windows(row, after, calls):
    return len(row) == calls and all(
        after < start < end and ms > 0 and math.isclose(ms, (end-start)/1e6, abs_tol=1e-6)
        and (i == 0 or start >= row[i-1][1]) for i, (start, end, ms) in enumerate(row))


def score(frozen, after, walls):
    """Timing uncertainty conditional on the frozen prediction. Resample whole rounds."""
    ids = [(c["mode"], c["file"]) for c in frozen["cells"]]
    grid = {(r["mode"], r["file"], r["round"]): r["windows"] for r in walls}
    if len(grid) != len(walls) or grid.keys() != {(m, f, i) for m, f in ids for i in range(ROUNDS)}:
        raise ValueError("incomplete or duplicate held-out rounds")
    errors = {k: [] for k in ("account_ms", "transfer_ms", "by_bytes_ms")}
    rng = random.Random(FROZEN)
    for cell in frozen["cells"]:
        mode, key = cell["mode"], cell["file"]
        rows = [grid[mode, key, i] for i in range(ROUNDS)]
        if any(not valid_windows(row, after, PLAN["calls"][mode]) for row in rows):
            raise ValueError("invalid window or held-out timing before freeze")
        def median(pick):
            return statistics.median(ms for row in pick for _, _, ms in row)
        observed = median(rows)
        dist = sorted(median(rng.choices(rows, k=ROUNDS)) for _ in range(2000))
        interval = [dist[49], dist[1949]]
        for model, cells in errors.items():
            cells.append(dict(mode=mode, file=key, predicted_ms=cell[model], measured_ms=observed,
                              measured_interval=interval, **residual(cell[model], observed, interval)))
    report = {m: dict(cells=v, **summary(v)) for m, v in errors.items()}
    better = all(abs(report["transfer_ms"][k]) < abs(report["account_ms"][k])
                 for k in ("mae_pct", "bias_pct", "worst_pct"))
    return dict(models=report, transfer_follow_up=better)


def perturbations(rows, profiles):
    """Matched per-worker work. Elapsed slowdown is measured without sampling."""
    for r in rows:
        if (r["work"] != kernel_work(int(r["cell"].split("-")[-1]))
                or not math.isfinite(r["ms"]) or r["ms"] <= 0):
            raise ValueError("invalid control")
    grid = {(r["cell"], r["round"]): r["ms"] for r in rows}
    if len(grid) != len(rows) or len(grid) != len(WORKERS) * 2 * ROUNDS:
        raise ValueError("unbalanced perturbations")
    result = {}
    rng = random.Random(42)
    for name in ("open", "lazy"):
        for n in WORKERS:
            key = f"{name}-{n}"
            profile_ = profiles[key]
            target = profile_["stages"].get(profile_["target"], {})
            ratios = [grid[key, i]/grid[f"{name}-1", i] for i in range(ROUNDS)]
            dist = sorted(statistics.median(rng.choices(ratios, k=ROUNDS)) for _ in range(2000))
            # Same-round contrasts of fixed work within this kernel only.
            # Keep partial phases missing. A slowdown does not identify its cause.
            phase_ratios = {}
            solo = profiles[f"{name}-1"]["target_rounds"]
            for metric in ("instructions_per_block", "cycles_per_block", "ref_cycles_per_block",
                           "llc_ref_per_wall_ns", "l2_demand_miss_per_block", "l2_prefetch_miss_per_block",
                           "stall_l2_miss_per_block", "stall_l3_miss_per_block", "stall_l2_miss_cycles_per_llc_ref"):
                series = profile_["target_rounds"]
                if metric in series and metric in solo:
                    values = [a/b for a,b in zip(series[metric], solo[metric], strict=True)]
                    samples = sorted(statistics.median(rng.choices(values, k=ROUNDS)) for _ in range(2000))
                    phase_ratios[metric] = dict(ratio=statistics.median(values),
                                                 paired_interval=[samples[49], samples[1949]])
            result[key] = dict(phase_ratios_to_one=phase_ratios, ms=statistics.median(grid[key, i] for i in range(ROUNDS)),
                               elapsed_ratio_to_one=statistics.median(ratios),
                               paired_interval=[dist[49], dist[1949]],
                               target=profile_["target"], coverage=profile_["coverage"],
                               phase={k: target.get(k) for k in (
                                   "instructions_per_block", "cycles_per_block", "ref_cycles_per_block",
                                   "l2_lines_in_line_gb_s", "l2_demand_miss_per_wall_ns",
                                   "l2_prefetch_miss_per_wall_ns", "llc_ref_per_block", "llc_ref_per_wall_ns", "llc_miss_per_block",
                                   "stall_l2_miss_per_block", "stall_l3_miss_per_block",
                                   "stall_l2_miss_cycles_per_llc_ref", "stall_l3_miss_cycles_per_llc_ref")})
    return result


def physical(out, build, machine):
    if not out.is_dir() or {p.name for p in out.iterdir()} != {"console.log", "commit.txt", "lscpu.txt"}:
        raise ValueError("requires a fresh attempt from run.sh")
    write(out / "run.json", dict(machine=machine, cores=cores(), manifest=build, perf=measure.sh("perf", "--version"),
                                 pin=measure.commit_of("HEAD"), hz=HZ, passes=PASSES, preflight=preflight()))
    frozen = json.loads(PREDICTIONS.read_text())
    write(out / "predictions.json", frozen)
    after = time.monotonic_ns()
    write(out / "freeze.json", dict(sha256=FROZEN, written_at_monotonic_ns=after))
    walls = []
    with (out / "walls.jsonl").open("x") as f:
        for i in range(ROUNDS):
            order = frozen["cells"][i:] + frozen["cells"][:i]
            for c in order if i % 2 == 0 else reversed(order):
                mode, key = c["mode"], c["file"]
                cmd, validate = route(mode, key, PLAN["calls"][mode])
                windows, _ = validate(measure.sh(*cmd))
                walls.append(dict(mode=mode, file=key, round=i, windows=windows))
                print(json.dumps(walls[-1]), file=f, flush=True)
    # Compute before the PMU sweep, but only publish a complete attempt.
    scores = score(frozen, after, walls)
    binaries = {k: Binary(BIN / k, TREE) for k in ("kernel", "recal_driver")}
    jobs = [(cell, "recal_driver", *route(m, key, PLAN["calls"][m]))
            for cell, (m, key) in ROUTE_FILES.items()]
    jobs += [(f"{k}-{w}", "kernel", *kernel(k, w)) for w in WORKERS for k in ("open", "lazy")]
    trials, controls = [], []
    with gzip.open(out / "samples.jsonl.gz", "xt") as raw, (out / "control.jsonl").open("x") as control:
        for i in range(ROUNDS):
            for cell, exe, cmd, validate in jobs if i % 2 == 0 else reversed(jobs):
                if exe == "kernel":
                    windows, work = validate(measure.sh(*cmd))
                    controls.append(dict(cell=cell, round=i, ms=windows[0][2], work=work))
                    print(json.dumps(controls[-1]), file=control, flush=True)
                for group in PASSES:
                    r = collect(binaries[exe], cmd, group, WORK / "perf.data", validate)
                    r.update(cell=cell, round=i)
                    raw.write(json.dumps(r) + "\n")
                    raw.flush()
                    trials.append({k: v for k, v in r.items() if k not in ("cells", "places")})
            print(f"counter round {i+1} of {ROUNDS}", flush=True)
    for name, b in binaries.items():
        with gzip.open(out / f"{name}-addresses.json.gz", "xt") as f:
            json.dump(b.stage_of, f)
    profiles = profile(trials, ROUNDS)
    if set(profiles) != {j[0] for j in jobs}:
        raise ValueError("missing cells")
    write(out / "perturbations.json", perturbations(controls, profiles))
    write(out / "profiles.json", profiles)
    write(out / "scores.json", scores)
    (out / "outcome.txt").write_text("RECORDED diagnostic only. Inspect coverage per cell. No price promoted.\n")


def main():
    ap = argparse.ArgumentParser()
    mode = ap.add_mutually_exclusive_group(required=True)
    mode.add_argument("--dry", action="store_true")
    mode.add_argument("--physical", type=Path, metavar="RUN_DIRECTORY")
    args = ap.parse_args()
    machine = measure.machine()
    if not args.dry:
        check_machine(machine)
        if measure.sh("git", "status", "--porcelain", "--", "research/cost-map", cwd=ROOT):
            raise ValueError("dirty recipe")
    build = manifest()
    if json.loads((WORK / "manifest.json").read_text()) != build:
        raise ValueError("prepared binaries or recipe changed")
    if args.dry:
        dry_run()
    else:
        physical(args.physical.resolve(), build, machine)


if __name__ == "__main__":
    main()
