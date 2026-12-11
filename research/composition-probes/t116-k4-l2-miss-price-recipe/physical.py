"""Focused single-core i9-10900K PMU measurement of shipped K=4 Open walk L2-miss price a."""

import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time

from build import HERE, ROOT, SCREEN, build_k4, output, source_files
from capture import (
    CORE_EVENTS,
    DIAG_MIN_PERIOD,
    DIAG_RECORD_EVENTS,
    QUAL,
    RECORD_EVENTS,
    STAT_GROUPS,
    TARGET_PROCESS_SAMPLES,
    check_event_list,
    record,
    stat,
)
from score import MIN_ROUND_WALK_SAMPLES, PASSES, ROUNDS, reduce_runs, write_json

sys.path.insert(0, str(QUAL))
from scope_audit import audit_jumps

SEED = SCREEN["seed"]
TARGET_CPU = 2
PMU_BUDGET_SECONDS = 20 * 60
DIAG_MIN_WALK_SAMPLES = 1_000
OBSERVATIONS = ("wall", "stat_primary", "stat_l3", *RECORD_EVENTS)


def driver_wall(log):
    pattern = (
        rf"^blocks {SCREEN['expected_blocks']} bytes {SCREEN['expected_bytes']} "
        rf"fold {SCREEN['expected_fold']} ms (\d+\.\d+)$"
    )
    match = re.search(pattern, log, re.M)
    if not match or float(match.group(1)) <= 0:
        raise ValueError(f"wrong driver output/CRC fold or wall: {log.strip()!r}")
    return float(match.group(1))


def schedule():
    rng = random.Random(SEED)
    for rnd in range(ROUNDS):
        jobs = list(OBSERVATIONS)
        rng.shuffle(jobs)
        yield rnd, jobs


def read(path):
    return Path(path).read_text().strip()


def package_temp_c():
    best = None
    for hw in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (hw / "name").read_text().strip() != "coretemp":
                continue
        except OSError:
            continue
        for lab in hw.glob("temp*_label"):
            try:
                if not lab.read_text().startswith("Package"):
                    continue
                val = int((hw / lab.name.replace("_label", "_input")).read_text()) / 1000.0
            except (OSError, ValueError):
                continue
            best = val if best is None else max(best, val)
    return best


def facts(cpu):
    cpufreq = Path(f"/sys/devices/system/cpu/cpu{cpu}/cpufreq")
    return {
        "frequency_khz": read(cpufreq / "scaling_cur_freq"),
        "governor": read(cpufreq / "scaling_governor"),
        "no_turbo": read("/sys/devices/system/cpu/intel_pstate/no_turbo"),
        "siblings": read(f"/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list"),
        "temp_c": package_temp_c(),
    }


def target(out):
    info = read("/proc/cpuinfo").split("\n\n")[0]
    cpu_field = dict(line.split(":", 1) for line in info.splitlines() if ":" in line)
    cpu_field = {k.strip(): v.strip() for k, v in cpu_field.items()}
    if (
        cpu_field["vendor_id"] != "GenuineIntel"
        or cpu_field["cpu family"] != "6"
        or cpu_field["model"] != "165"
        or "i9-10900K" not in cpu_field["model name"]
    ):
        raise ValueError("requires the registered 06-A5 i9-10900K")
    if TARGET_CPU not in os.sched_getaffinity(0):
        raise ValueError(f"registered logical CPU {TARGET_CPU} unavailable")
    os.sched_setaffinity(0, {TARGET_CPU})
    write_json(
        Path(out) / "host.json",
        {
            "cpuinfo": cpu_field,
            "cpu": TARGET_CPU,
            "regime": facts(TARGET_CPU),
            "kernel": os.uname().release,
            "passes": PASSES,
            "rounds": ROUNDS,
            "seed": SEED,
            "boot_id": read("/proc/sys/kernel/random/boot_id"),
        },
    )
    return TARGET_CPU


def prepare_k4(scratch, files, out):
    binary = build_k4(scratch, files, out)
    asm = output("objdump", "-Cd", str(binary), text=True)
    bad = audit_jumps(asm, 4)
    if bad:
        raise ValueError(f"K=4 has unexpected external jumps in a walk root: {bad}")
    return [binary, str(PASSES), *files]


def calibrate_periods(cmd, out, disabled=None):
    """Single K=4 pre-measurement calibration setting constant per-event periods (~20 kHz)."""
    perf_list = output("perf", "list", "--details", text=True)
    (Path(out) / "perf-list-details.txt").write_text(perf_list)
    (Path(out) / "perf-list-v.txt").write_text(output("perf", "list", "-v", text=True))
    (Path(out) / "perf-version.txt").write_text(
        output("perf", "version", "--build-options", text=True)
    )
    check_event_list(perf_list)

    totals = {}
    deadline = time.monotonic() + 180
    for group_name in STAT_GROUPS:
        try:
            vals, log = stat(
                cmd, group_name, Path(out) / f"calibration-{group_name}.csv", deadline
            )
            driver_wall(log)
        except (OSError, ValueError, subprocess.SubprocessError) as exc:
            if group_name == "primary":
                raise
            if disabled is not None:
                for diag_kind in ("stat_l3", *DIAG_RECORD_EVENTS):
                    disabled[diag_kind] = f"{group_name} calibration failed: {exc}"
            continue
        for key, value in vals.items():
            totals.setdefault(key, value)

    periods = {}
    for key in RECORD_EVENTS:
        if key not in totals:
            continue
        floor = DIAG_MIN_PERIOD if key in DIAG_RECORD_EVENTS else 1
        periods[key] = max(floor, totals[key] // TARGET_PROCESS_SAMPLES)
    return periods, totals


def measure(cmd, periods, cpu, scratch, out, disabled):
    results = []
    pmu_seconds = float(PMU_BUDGET_SECONDS)
    registered = json.loads((Path(out) / "host.json").read_text())["regime"]

    for rnd, jobs in schedule():
        row = {
            "round": rnd,
            "jobs": jobs,
            "groups": {},
            "sampled": {},
            "errors": {},
            "regime_before": facts(cpu),
        }
        for kind in jobs:
            label = f"r{rnd:02d}-k4-{kind}"
            if kind == "wall":
                start_ns = time.monotonic_ns()
                row["wall"] = driver_wall(
                    output(*map(str, cmd), stderr=subprocess.STDOUT, text=True)
                )
                row["process_wall"] = (time.monotonic_ns() - start_ns) / 1e6
                continue
            if periods is None or kind in disabled:
                continue
            if kind not in ("stat_primary", "stat_l3") and kind not in periods:
                disabled[kind] = "missing calibrated period"
                continue
            if pmu_seconds <= 0:
                disabled[kind] = "PMU time budget exhausted"
                continue
            t0 = time.monotonic()
            deadline = t0 + pmu_seconds
            try:
                if kind in ("stat_primary", "stat_l3"):
                    group_name = "primary" if kind == "stat_primary" else "l3_diag"
                    vals, log = stat(cmd, group_name, Path(out) / (label + ".csv"), deadline)
                    row["groups"][group_name] = {
                        "counts": vals,
                        "profiled_wall": driver_wall(log),
                    }
                else:
                    retain = rnd == 0 and kind == "instructions"
                    report = record(
                        cmd,
                        kind,
                        periods[kind],
                        cpu,
                        scratch,
                        out,
                        label,
                        deadline,
                        retain=retain,
                    )
                    report["profiled_wall"] = driver_wall(read(Path(out) / (label + ".log")))
                    row["sampled"][kind] = report
                    min_samples = (
                        DIAG_MIN_WALK_SAMPLES
                        if kind in DIAG_RECORD_EVENTS
                        else MIN_ROUND_WALK_SAMPLES
                    )
                    if report["samples"].get("walk", 0) < min_samples:
                        disabled[kind] = (
                            f"{label}: walk samples {report['samples'].get('walk', 0)} < {min_samples}"
                        )
            except (OSError, ValueError, subprocess.SubprocessError) as exc:
                row["errors"][kind] = str(exc)
                disabled[kind] = str(exc)
            finally:
                pmu_seconds -= time.monotonic() - t0

        row["regime_after"] = facts(cpu)
        for key in ("no_turbo", "governor", "siblings"):
            if not (registered[key] == row["regime_before"][key] == row["regime_after"][key]):
                raise ValueError(f"regime changed during round {rnd}: {key}")
        results.append(row)
        write_json(Path(out) / "rounds.json", results)
    return results


def main(out):
    out = Path(out).resolve()
    cpu = target(out)
    scratch_parent = ROOT / "target/t116-k4-l2-miss-price"
    scratch_parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=scratch_parent) as tmp:
        scratch = Path(tmp)
        if shutil.disk_usage(scratch).free < 8 * 1024**3:
            raise ValueError("less than 8 GiB free for build and one scratch recording")
        if not (ROOT / "windows/wikidata-20261019/w00.bin").exists():
            if subprocess.run(
                ["git", "cat-file", "-e", SCREEN["input_branch"]], capture_output=True
            ).returncode:
                subprocess.run(["git", "fetch", "origin", "refs/heads/bench-data"], check=True)
        files = source_files(scratch)
        cmd = prepare_k4(scratch, files, out)
        disabled = {}
        try:
            periods, cal_totals = calibrate_periods(cmd, out, disabled)
            write_json(out / "calibration.json", {"totals": cal_totals, "periods": periods})
        except (OSError, ValueError, subprocess.SubprocessError) as exc:
            periods = None
            write_json(out / "pmu-qualification-error.json", {"error": str(exc)})
        write_json(out / "periods.json", periods)
        measure(cmd, periods, cpu, scratch, out, disabled)
        write_json(out / "disabled-events.json", disabled)
        reduce_runs(out)


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
