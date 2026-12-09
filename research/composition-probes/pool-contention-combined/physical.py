#!/usr/bin/env python3
"""Frozen physical i9 combined-dose contention-competitor test (decoder-composition--pool-contention-combined).

Registration: research/composition-probes/pool-contention-combined/README.md (frozen before data).
Recipe: `just bench-pool-contention-combined` (physical.sh). The whole-block pool at nine workers
in the faithful lending cell (`5ba9b1e5`), window 9 alone (`PW9Ca0nL`), window 9 with resident
capacity (`+cap6`: 2x3 MiB @ 6.0 GB/s), window 9 with the frozen UNREPRODUCED combined stream
dose (`+read+write`: 2x256 MiB @ 4.65 GB/s + 2x256 MiB @ 4.35 GB/s), window 9 with combined
capacity + output stream (`+cap6+write`), and default window 36 (`PCa0nL`) as reference, each
with one per-thread part pass (`H1`, `H2`, `H3`). Diagnostic only: no production change,
adoption or release gate.

    python3 physical.py run OUT_DIR [--smoke]
    python3 physical.py score OUT_DIR [--smoke]
"""

from __future__ import annotations

import argparse
import json
import math
import os
import random
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))

import ideal_screen as base  # noqa: E402
from mtf_fold import paired_ratio_ci, t_crit_95  # noqa: E402

RECIPE = "bench-pool-contention-combined"
# the decoder library the child builds: the pool-thread-counters pin (#2873), Test and Miri green
LIB_PIN = "5ba9b1e5e4313f9ad10749f0871fe62abec3edc3"
LIB_PATHS = (
    "Cargo.toml",
    "Cargo.lock",
    "README.md",
    "LICENSE-MIT",
    "LICENSE-APACHE",
    "src",
    "benches",
    "examples",
    "tests",
)
LIB_DIR = Path("target") / "pool-contention-combined" / "lib"
REGISTRATION = HERE / "README.md"

POOL9, POOLW9 = "PCa0nL", "PW9Ca0nL"
CAP6 = "PW9Ca0nL+cap6"
READ_WRITE = "PW9Ca0nL+read+write"
CAP6_WRITE = "PW9Ca0nL+cap6+write"
ARMS = (POOLW9, CAP6, READ_WRITE, CAP6_WRITE, POOL9)
POOLED = ARMS

COMPONENT_THREADS = 2
# per-component frozen doses (src/main.rs): (threads, bytes_per_thread, rate_bps_per_thread)
COMPONENT_DOSE = {
    "cap": (COMPONENT_THREADS, 3 << 20, 6.0e9),
    "read": (COMPONENT_THREADS, 256 << 20, 4.65e9),
    "write": (COMPONENT_THREADS, 256 << 20, 4.35e9),
}
# aggressor arms: key -> (arm_key, display_name, tuple of component classes)
AGGRESSOR_ARMS = {
    CAP6: ("cap6", "CAP6", ("cap",)),
    READ_WRITE: ("read+write", "READ+WRITE", ("read", "write")),
    CAP6_WRITE: ("cap6+write", "CAP6+WRITE", ("cap", "write")),
}
WALKS = {a: "codes" for a in ARMS}

# the part passes (src/phase.rs parts::PASSES at LIB_PIN); no uncounted twins here
PASSES = ("H1", "H2", "H3")
SMOKE_PASSES = ("SW",)
EVENTS = {
    "H1": ("cycles", "instructions", "stalls_total", "stalls_l2_miss", "stalls_l3_miss"),
    "H2": ("cycles", "instructions", "llc_miss", "offcore_all_data_rd", "offcore_demand_rfo"),
    "H3": (
        "cycles",
        "instructions",
        "l2_lines_out_non_silent",
        "l2_pf_miss",
        "offcore_l3_miss_demand_rd",
    ),
    "SW": ("task_clock_ns", "page_faults"),
}
PARTS = ("other", "read", "front", "invert", "finish")
DECODE_PARTS = ("front", "invert", "finish")
COMPONENTS = {
    "dram_stall": lambda e: e["stalls_l3_miss"],
    "l3_hit_stall": lambda e: e["stalls_l2_miss"] - e["stalls_l3_miss"],
    "core_stall": lambda e: e["stalls_total"] - e["stalls_l2_miss"],
    "not_stalled": lambda e: e["cycles"] - e["stalls_total"],
}
LINE = 64


def cell(arm: str, p: str) -> str:
    """A cell's name: the arm, and its pass after a colon."""
    return f"{arm}:{p}" if p else arm


def split(c: str) -> tuple[str, str]:
    """A cell's arm and pass."""
    a, _, p = c.partition(":")
    return a, p


def cells(passes: tuple[str, ...]) -> tuple[str, ...]:
    """Ordered (arm:pass) cells for the requested passes."""
    return tuple(cell(a, p) for p in passes for a in ARMS)


def workers_of(arm: str, threads: int) -> int:
    """The pool's workers at `threads` requested threads."""
    return threads - 1


def window_of(arm: str, workers: int) -> int:
    """The pool's window: 9 for PW9Ca0nL and its aggressor arms, else the default, four a worker."""
    return 9 if arm.startswith(POOLW9) else 4 * workers


def expected_aggressor_threads(arm: str) -> list[str]:
    """Sorted expected `aggr-{class}-{k}` thread names for an arm."""
    if arm not in AGGRESSOR_ARMS:
        return []
    _, _, comps = AGGRESSOR_ARMS[arm]
    out = []
    for cls in comps:
        n_threads = COMPONENT_DOSE[cls][0]
        for k in range(n_threads):
            out.append(f"aggr-{cls}-{k}")
    return sorted(out)


# frozen thresholds (README, decision rule)
CONCURRENCY_MATCH = 0.10  # mean active decoders within 10% of base
SCHEDULED = 0.995  # counted cells' summed running time at least this share of enabled
CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # i9-10900K nominal (reference-cycle) rate
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

THREADS = 10
ROUNDS = 12
SEED = 20261219
TIMEOUT_S = 180.0
SMOKE_THREADS = 8
SMOKE_ROUNDS = 3

DECODED_BYTES = 838_800_784
TEMP_VOID_C = 5.0
MEASUREMENT_CAP_S = 5400.0

# combined-dose decision thresholds (README)
REPRODUCES = 0.70  # combined aggressor reproduces >= 70% of default excess E
DOSE_SHORT = 0.90  # slowest thread realised rate < 90% of paced rate
RESIDENT = 0.10  # cap component own LLC misses > 10% of touched line bytes -> CAP-NOT-RESIDENT
L2_CLEAN = 0.05  # walk L2 traffic per block within 5% of window 9
PREFETCH_LOST = 0.10  # walk L2 prefetch requests per block <= 0.90x with upper CI < 1
DEMAND_MISS_MATCH = 0.50  # walk demand L3 misses reach >= 50% of default's excess over base


class InvalidRun(RuntimeError):
    """A frozen precondition failed: nothing is measured or scored."""


def package_temp_c() -> float | None:
    """The hottest coretemp package sensor in degrees C, or None if unreadable."""
    best = None
    for hw in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (hw / "name").read_text().strip() != "coretemp":
                continue
        except OSError:
            continue
        for label in hw.glob("temp*_label"):
            try:
                if not label.read_text().startswith("Package"):
                    continue
                v = int((hw / label.name.replace("_label", "_input")).read_text()) / 1000
            except (OSError, ValueError):
                continue
            best = v if best is None else max(best, v)
    return best


def child(cmd: list[str], timeout: float, env: dict[str, str] | None = None) -> dict[str, Any]:
    """One fresh child process with per-child rusage."""
    with tempfile.TemporaryFile() as out_f, tempfile.TemporaryFile() as err_f:
        proc = subprocess.Popen(cmd, stdout=out_f, stderr=err_f, start_new_session=True, env=env)
        timed_out = False

        def kill() -> None:
            nonlocal timed_out
            timed_out = True
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except OSError:
                pass

        timer = threading.Timer(timeout, kill)
        timer.start()
        try:
            _pid, status, ru = os.wait4(proc.pid, 0)
        finally:
            timer.cancel()
        out_f.seek(0)
        err_f.seek(0)
        return {
            "rc": os.waitstatus_to_exitcode(status),
            "timed_out": timed_out,
            "stdout": out_f.read().decode("utf-8", "replace"),
            "stderr": err_f.read().decode("utf-8", "replace")[-4000:],
            "user_s": ru.ru_utime,
            "sys_s": ru.ru_stime,
            "maxrss_kib": ru.ru_maxrss,
        }


def extract_lib(root: Path) -> dict[str, Any]:
    """The decoder library at LIB_PIN, extracted fresh under target/ for the child's path dependency."""
    have = subprocess.run(
        ["git", "-C", str(root), "cat-file", "-e", f"{LIB_PIN}^{{commit}}"], capture_output=True
    )
    if have.returncode != 0:
        subprocess.run(["git", "-C", str(root), "fetch", "--quiet", "origin", LIB_PIN], check=True)
    dest = root / LIB_DIR
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    arch = subprocess.run(
        ["git", "-C", str(root), "archive", LIB_PIN, *LIB_PATHS], capture_output=True, check=True
    ).stdout
    subprocess.run(["tar", "-x", "-C", str(dest)], input=arch, check=True)
    tree = subprocess.run(
        ["git", "-C", str(root), "rev-parse", f"{LIB_PIN}^{{tree}}"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    return {"pin": LIB_PIN, "tree": tree, "paths": list(LIB_PATHS), "dir": str(LIB_DIR)}


def build(root: Path) -> tuple[Path, dict[str, Any]]:
    """Build the child (`--locked --release`) on the decoder library at LIB_PIN."""
    lib = extract_lib(root)
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    screen = base._cargo_build_artifact(
        ["cargo", "build", "--manifest-path", str(HERE / "Cargo.toml"), "--locked", "--release"],
        target_name="pool-contention-combined",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return screen, {
        "pool_contention_combined": {"path": str(screen), "sha256": base.sha256_file(screen)},
        "library": lib,
    }


def schedule(rounds: int, all_cells: tuple[str, ...]) -> list[list[str]]:
    """Every cell once per round, in a seeded random order (complete paired rounds)."""
    return [random.Random(SEED + r).sample(list(all_cells), len(all_cells)) for r in range(rounds)]


def parse_imc(text: str) -> dict[str, Any] | None:
    """Bytes and enabled share per IMC event from `perf stat -x,` output, or None."""
    got: dict[str, Any] = {}
    for line in text.splitlines():
        parts = [p.strip() for p in line.split(",")]
        if len(parts) < 3 or line.startswith("#"):
            continue
        name = parts[2]
        if name not in IMC_EVENTS:
            continue
        try:
            val = float(parts[0])
        except ValueError:
            return None
        if parts[1] not in SCALE:
            return None
        pct = None
        if len(parts) >= 5 and parts[4]:
            try:
                pct = float(parts[4])
            except ValueError:
                pct = None
        got[name] = {"bytes": val * SCALE[parts[1]], "unit": parts[1], "enabled_pct": pct}
    if set(got) != set(IMC_EVENTS):
        return None
    return got


def parse_clock(text: str) -> dict[str, float] | None:
    """System-wide cycles and reference cycles from `perf stat -x,` output, or None."""
    got: dict[str, float] = {}
    for line in text.splitlines():
        parts = [p.strip() for p in line.split(",")]
        if len(parts) < 3 or line.startswith("#") or parts[2] not in CLOCK_EVENTS:
            continue
        try:
            got[parts[2]] = float(parts[0])
        except ValueError:
            return None
    return got if set(got) == set(CLOCK_EVENTS) and got["ref-cycles"] > 0 else None


def median_or_none(v: list[float | None]) -> float | None:
    """The median of the readings present, or None if any is missing."""
    return None if not v or any(x is None for x in v) else statistics.median(v)


def imc_idle() -> dict[str, Any] | None:
    """One idle memory-controller reading over IDLE_S seconds: bytes per second, or None."""
    with tempfile.NamedTemporaryFile(suffix=".csv") as f:
        t0 = time.monotonic()
        rc = subprocess.run(
            [
                "perf",
                "stat",
                "-a",
                "-x,",
                "-o",
                f.name,
                "-e",
                ",".join(IMC_EVENTS),
                "--",
                "sleep",
                str(IDLE_S),
            ],
            capture_output=True,
        ).returncode
        dt = time.monotonic() - t0
        parsed = parse_imc(Path(f.name).read_text()) if rc == 0 else None
    if parsed is None:
        return None
    return {
        "seconds": dt,
        "rate_bps": sum(e["bytes"] for e in parsed.values()) / dt,
        "event_rate_bps": {k: e["bytes"] / dt for k, e in parsed.items()},
    }


def imc_preflight() -> dict[str, Any]:
    """Whether system-wide IMC counting works for this user, and why not."""
    paranoid = None
    try:
        paranoid = Path("/proc/sys/kernel/perf_event_paranoid").read_text().strip()
    except OSError:
        pass
    if shutil.which("perf") is None:
        return {"ok": False, "why": "perf not installed", "paranoid": paranoid}
    idle = imc_idle()
    if idle is None:
        return {"ok": False, "why": "perf stat -a on uncore_imc failed", "paranoid": paranoid}
    return {"ok": True, "paranoid": paranoid, "idle": idle}


def run(out: Path, *, smoke: bool, root: Path = base.ROOT) -> int:
    """Run the frozen attempt into `out` and score it."""
    out.mkdir(parents=True, exist_ok=True)
    threads = SMOKE_THREADS if smoke else THREADS
    rounds = SMOKE_ROUNDS if smoke else ROUNDS
    passes = SMOKE_PASSES if smoke else PASSES
    if not smoke:
        base.check_baseline_env()
    git = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    (out / "commits.txt").write_text(
        f"head {git['head']}\nperformance_fingerprint {git['performance_fingerprint']}\n"
    )
    host = base.check_host(out, require_i9=not smoke, require_perf=False)
    screen, bins = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    imc = imc_preflight()
    print(f"memory-controller counters: {imc}", flush=True)
    paranoid = imc.get("paranoid")
    with tempfile.TemporaryDirectory(prefix="mibz2-pool-contention-combined-") as tmp_s:
        tmp = Path(tmp_s)
        corpus = (
            base.materialize_smoke_corpus(tmp)
            if smoke
            else base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
        )
        ref = base.reference_decompress(corpus)
        if not smoke and ref["out"] != DECODED_BYTES:
            raise InvalidRun(f"wikidata x4 decodes to {ref['out']} bytes")
        all_cells = cells(passes)
        provenance = {
            "recipe": RECIPE,
            "smoke": smoke,
            "git": after,
            "registration_sha256": base.sha256_file(REGISTRATION),
            "physical_py_sha256": base.sha256_file(Path(__file__)),
            "threads": threads,
            "rounds": rounds,
            "seed": SEED,
            "arms": list(ARMS),
            "passes": list(passes),
            "cells": list(all_cells),
            "imc": imc,
            "perf_event_paranoid": paranoid,
            "corpus_sha256": base.sha256_file(corpus),
            "reference": ref,
            "binaries": bins,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        order = schedule(rounds, all_cells)
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for r, todo in enumerate(order):
                if capped:
                    break
                for pos, c in enumerate(todo):
                    if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                        capped = True
                        print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                        break
                    arm, p = split(c)
                    cmd = [str(screen), str(corpus), str(threads), arm, ref["sha256"]]
                    idle = imc_idle() if imc["ok"] else None
                    temp = package_temp_c()
                    sys_events = IMC_EVENTS if p else IMC_EVENTS + CLOCK_EVENTS
                    env = {
                        k: v
                        for k, v in os.environ.items()
                        if k not in ("MIBZ2_PART_PASS", "MIBZ2_PHASE_PASS")
                    }
                    if p:
                        env["MIBZ2_PART_PASS"] = p
                    with tempfile.TemporaryDirectory(prefix="pcc2-perf-") as fd:
                        perf_csv = Path(fd) / "imc.csv"
                        if imc["ok"]:
                            ctl, ack = Path(fd) / "ctl", Path(fd) / "ack"
                            os.mkfifo(ctl)
                            os.mkfifo(ack)
                            cmd = [
                                "perf",
                                "stat",
                                "-a",
                                "-D",
                                "-1",
                                f"--control=fifo:{ctl},{ack}",
                                "-x,",
                                "-o",
                                str(perf_csv),
                                "-e",
                                ",".join(sys_events),
                                "--",
                                *cmd,
                                "--perf-ctl-fifo",
                                str(ctl),
                                "--perf-ack-fifo",
                                str(ack),
                            ]
                        res = child(cmd, TIMEOUT_S, env)
                        perf_text = perf_csv.read_text() if imc["ok"] and perf_csv.exists() else ""
                        imc_row = parse_imc(perf_text) if perf_text else None
                        clock_row = parse_clock(perf_text) if perf_text and not p else None
                    row: dict[str, Any] = {
                        "round": r,
                        "position": pos,
                        "cell": c,
                        "arm": arm,
                        "pass": p,
                        "temp_c_before": temp,
                    }
                    row |= {k: res[k] for k in ("rc", "timed_out", "user_s", "sys_s", "maxrss_kib")}
                    row["imc"] = imc_row
                    row["clock"] = clock_row
                    row["imc_idle"] = idle
                    try:
                        row["child"] = json.loads(res["stdout"].strip().splitlines()[-1])
                    except (ValueError, IndexError):
                        row["child"] = None
                        row["stderr"] = res["stderr"]
                    raw.write(json.dumps(row) + "\n")
                    raw.flush()
                    print(
                        f"round {r} {c:>22}: rc {res['rc']} "
                        f"wall {row['child']['wall'] if row['child'] else 'n/a'}",
                        flush=True,
                    )
        base.save_json(
            out / "measurement.json",
            {"seconds": time.monotonic() - t0, "cap_s": MEASUREMENT_CAP_S, "capped": capped},
        )
    return score_dir(out, smoke=smoke)


def decoding(name: str, arm: str) -> bool:
    """A thread that decodes blocks: a pool worker."""
    if arm in POOLED:
        return name.startswith("pool-")
    return name.startswith("mibz2-") and name != "mibz2-scan" and name[6:].isdigit()


def role(name: str, arm: str) -> str:
    """Map a thread name to its accounting role; each aggressor class gets its own role."""
    if name.startswith("aggr-"):
        parts = name.split("-")
        if len(parts) == 3 and parts[1] in COMPONENT_DOSE:
            return f"aggr_{parts[1]}"
        return "aggressor"
    if decoding(name, arm):
        return "worker"
    if name == "mibz2-scan":
        return "scanner"
    if name == "main":
        return "caller"
    return "other"


def part_sums(c: dict[str, Any], p: str) -> dict[str, Any]:
    """One counted child's sums by role and part."""
    names = EVENTS[p]
    out: dict[str, Any] = {}
    for t in c["parts"]["threads"]:
        rl = role(t["name"], c["arm"])
        for part, w in t["parts"].items():
            d = out.setdefault(rl, {}).setdefault(
                part, {k: 0 for k in names} | {"enabled_ns": 0, "running_ns": 0, "windows": 0}
            )
            for k, v in zip(names, w["values"]):
                d[k] += v
            d["enabled_ns"] += w["enabled"]
            d["running_ns"] += w["running"]
            d["windows"] += w["windows"]
    return out


def add(ds: list[dict[str, Any]]) -> dict[str, Any]:
    """Sum numeric fields across a list of part dictionaries."""
    out: dict[str, Any] = {}
    for d in ds:
        for k, v in d.items():
            out[k] = out.get(k, 0) + v
    return out


def validate_aggressor_record(arm: str, ag: Any) -> str | None:
    """Validate child['aggressor'] against the arm's frozen multi-component spec."""
    if arm not in AGGRESSOR_ARMS:
        return None if ag is None else f"aggressors in an arm without them: {ag}"
    _, _, want_comps = AGGRESSOR_ARMS[arm]
    if not isinstance(ag, list) or len(ag) != len(want_comps):
        return f"aggressor record list mismatch: {ag}"
    for comp, want_cls in zip(ag, want_comps):
        if not isinstance(comp, dict):
            return f"aggressor component not dict: {comp}"
        n_threads, size, bps = COMPONENT_DOSE[want_cls]
        if (
            comp.get("class") != want_cls
            or comp.get("threads") != n_threads
            or comp.get("bytes_per_thread") != size
            or comp.get("rate_bps") != bps
            or len(comp.get("done_bytes", [])) != n_threads
            or len(comp.get("ns", [])) != n_threads
        ):
            return f"aggressor component {want_cls} mismatch: {comp}"
    return None


def validate(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> list[str]:
    """Frozen VOID checks; an empty list is a valid attempt."""
    problems = []
    rounds = prov["rounds"]
    all_cells = tuple(prov["cells"])
    expected = {(r, c) for r in range(rounds) for c in all_cells}
    seen = {}
    for row in rows:
        key = (row["round"], row["cell"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} rows")
        return problems
    ref = prov["reference"]
    plans = set()
    for (r, cname), row in sorted(seen.items()):
        a, p = split(cname)
        c = row["child"]
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"round {r} {cname}: failed child")
            continue
        if c["arm"] != a:
            problems.append(f"round {r} {cname}: child ran {c['arm']}")
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"]:
            problems.append(f"round {r} {cname}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"round {r} {cname}: invalid wall")
        plans.add((c["threads"], c["window"], c["lazy"], c["service"], c["pipelined"]))
        x = c["crossing"]
        lanes = c["c_record"]["walk_lanes"]
        if x["walk"] != WALKS[a]:
            problems.append(f"round {r} {cname}: walk {x['walk']}")
        if x["missing"] or x["bad"] or x["record_refused"]:
            problems.append(f"round {r} {cname}: supplied information missing or inconsistent {x}")
        if x["supplied"] != lanes:
            problems.append(
                f"round {r} {cname}: supplied {x['supplied']} of {lanes} four-lane blocks"
            )
        if not smoke and lanes == 0:
            problems.append(f"round {r} {cname}: no four-lane blocks (vacuous)")
        ct = c["c_timed"]
        if ct["replay_lanes"] != lanes or ct["constructed"] != 0 or ct["replay_fallback"] != 0:
            problems.append(
                f"round {r} {cname}: construction not ideal, a replay fell back, or routing changed"
            )
        if ct["replay_edge_copy_bytes"] != 0:
            problems.append(f"round {r} {cname}: scratch copy not skipped")
        workers = workers_of(a, prov["threads"])
        want_path = f"pool({workers} workers + delivering thread)"
        if c.get("timed_path") != want_path:
            problems.append(
                f"round {r} {cname}: timed path {c.get('timed_path')}, expected {want_path}"
            )
        want_window = window_of(a, workers)
        if c.get("pool_window") != want_window:
            problems.append(
                f"round {r} {cname}: pool window {c.get('pool_window')}, expected {want_window}"
            )
        if c.get("candidates") != c.get("blocks"):
            problems.append(
                f"round {r} {cname}: {c.get('candidates')} pool candidates for {c.get('blocks')} blocks"
            )
        if (
            c.get("traced") is not False
            or c.get("per_pass") is not False
            or c.get("copied_bytes") != 0
        ):
            problems.append(f"round {r} {cname}: traced, per-byte count or copy wrong for the arm")
        parts = c.get("parts")
        if not p:
            if parts is not None:
                problems.append(f"round {r} {cname}: an uncounted cell counted")
            continue
        if not isinstance(parts, dict) or parts.get("pass") != p:
            problems.append(f"round {r} {cname}: part pass missing or not {p}")
            continue
        if parts.get("errors"):
            problems.append(f"round {r} {cname}: counter errors {parts['errors'][:2]}")
            continue
        if len(parts.get("events", [])) != len(EVENTS[p]):
            problems.append(
                f"round {r} {cname}: {len(parts.get('events', []))} events, expected {len(EVENTS[p])}"
            )
            continue
        names = [t["name"] for t in parts["threads"]]
        dec = [n for n in names if decoding(n, a)]
        if "main" not in names or len(dec) > workers or not dec or len(set(names)) != len(names):
            problems.append(f"round {r} {cname}: counted threads {sorted(names)}")
        aggr = sorted(n for n in names if n.startswith("aggr-"))
        want_aggr = expected_aggressor_threads(a)
        if aggr != want_aggr:
            problems.append(f"round {r} {cname}: aggressor threads {aggr}, expected {want_aggr}")
        ag_err = validate_aggressor_record(a, c.get("aggressor"))
        if ag_err:
            problems.append(f"round {r} {cname}: {ag_err}")
        inverts = sum(
            t["parts"]["invert"]["windows"] for t in parts["threads"] if decoding(t["name"], a)
        )
        if inverts != c["blocks"]:
            problems.append(f"round {r} {cname}: {inverts} invert windows for {c['blocks']} blocks")
        if any(
            t["parts"][x]["windows"]
            for t in parts["threads"]
            if not decoding(t["name"], a)
            for x in DECODE_PARTS
        ):
            problems.append(f"round {r} {cname}: decode parts on a thread that does not decode")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
    if len(plans) != 1:
        problems.append(f"decoder plan differs between children: {sorted(plans)}")
    return problems


def event_bytes(row: dict[str, Any], event: str) -> float | None:
    """One memory-controller event's idle-corrected bytes over the timed decode, or None."""
    m, idle = row.get("imc"), row.get("imc_idle")
    if not m or not idle or event not in m or event not in idle.get("event_rate_bps", {}):
        return None
    e = m[event]
    if e["enabled_pct"] is not None and e["enabled_pct"] < 99.5:
        return None
    return e["bytes"] - idle["event_rate_bps"][event] * row["child"]["wall"]


def paired_diff_ci(a: list[float], b: list[float]) -> tuple[float, float, float]:
    """Mean of paired differences a[i] - b[i] and its two-sided 95% t-interval."""
    d = [x - y for x, y in zip(a, b)]
    n = len(d)
    if n < 2:
        return float("nan"), float("nan"), float("nan")
    m = statistics.fmean(d)
    half = t_crit_95(n - 1) * statistics.stdev(d) / math.sqrt(n)
    return m, m - half, m + half


def score_dir(out: Path, *, smoke: bool = False) -> int:
    """Score `out` and write score.json and outcome.txt."""
    prov = json.loads((out / "provenance.json").read_text())
    rows = [json.loads(line) for line in (out / "raw_runs.jsonl").read_text().splitlines() if line]
    res = score(rows, prov, smoke=smoke)
    base.save_json(out / "score.json", res)
    (out / "outcome.txt").write_text(res["outcome"] + "\n")
    print(json.dumps(res["summary"], indent=1, default=str))
    print(res["outcome"])
    return 0


def ci_cls(ci: tuple[float, float, float] | None, zero: float = 0.0) -> str:
    """Classify a confidence interval against `zero` as ABOVE, BELOW, UNRESOLVED or UNMEASURED."""
    if ci is None or any(not math.isfinite(x) for x in ci):
        return "UNMEASURED"
    return "ABOVE" if ci[1] > zero else ("BELOW" if ci[2] < zero else "UNRESOLVED")


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and combined-dose decision rule over every row (README)."""
    problems = validate(rows, prov, smoke=smoke)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    rounds = prov["rounds"]
    all_cells = tuple(prov["cells"])
    passes = tuple(prov["passes"])
    by: dict[str, list[dict[str, Any]]] = {c: [{}] * rounds for c in all_cells}
    for row in rows:
        by[row["cell"]][row["round"]] = row
    wall = {c: [by[c][r]["child"]["wall"] for r in range(rounds)] for c in all_cells}
    by_cell_temp = {
        c: [
            by[c][r]["temp_c_before"]
            for r in range(rounds)
            if by[c][r]["temp_c_before"] is not None
        ]
        for c in all_cells
    }
    med_t = {c: statistics.median(v) for c, v in by_cell_temp.items() if v}
    if med_t and max(med_t.values()) - min(med_t.values()) > TEMP_VOID_C:
        span = max(med_t.values()) - min(med_t.values())
        return {
            "outcome": f"VOID: cell median package temperatures span {span:.1f} C",
            "problems": ["temperature"],
            "summary": {},
        }
    summary: dict[str, Any] = {"cells": {}, "imc": prov.get("imc")}
    for c in all_cells:
        reads = [event_bytes(by[c][r], IMC_EVENTS[0]) for r in range(rounds)]
        writes = [event_bytes(by[c][r], IMC_EVENTS[1]) for r in range(rounds)]
        summary["cells"][c] = {
            "median_wall_s": statistics.median(wall[c]),
            "median_imc_read_bytes": median_or_none(reads),
            "median_imc_write_bytes": median_or_none(writes),
        }

    sums = {
        c: [part_sums(by[c][r]["child"], split(c)[1]) for r in range(rounds)] for c in all_cells
    }
    sched = {}
    for p in passes:
        en = run_ = 0
        for a in ARMS:
            for s in sums[cell(a, p)]:
                for rl in s.values():
                    for d in rl.values():
                        en += d["enabled_ns"]
                        run_ += d["running_ns"]
        sched[p] = run_ / en if en else 0.0
    summary["scheduled_share"] = sched
    ok_pass = {p: sched.get(p, 0) >= SCHEDULED for p in passes}

    def series(a: str, p: str, f) -> list[float]:
        return [f(s) for s in sums[cell(a, p)]]

    def k_of(rl: str, part: str, k: str):
        return lambda s: s.get(rl, {}).get(part, {}).get(k, 0)

    def per_block(part: str, k: str):
        """Workers' lines of event `k` in `part` per invert window (one Open block), in bytes."""

        def f(s: dict[str, Any]) -> float:
            w = s.get("worker", {})
            blocks = w.get("invert", {}).get("windows", 0)
            return w.get(part, {}).get(k, 0) * LINE / blocks if blocks else float("nan")

        return f

    def active(a: str) -> list[float]:
        return [
            add([s.get("worker", {}).get(x, {}) for x in DECODE_PARTS]).get("enabled_ns", 0)
            / (by[cell(a, "H1")][r]["child"]["wall"] * 1e9)
            for r, s in enumerate(sums[cell(a, "H1")])
        ]

    def realised_per_component(a: str, p: str) -> dict[str, list[float]]:
        """Slowest thread realised/paced ratio per round, keyed by component class."""
        _, _, comps = AGGRESSOR_ARMS[a]
        out: dict[str, list[float]] = {cls: [] for cls in comps}
        for r in range(rounds):
            ag_list = by[cell(a, p)][r]["child"]["aggressor"]
            for comp in ag_list:
                cls = comp["class"]
                ratio = min(
                    b / (n / 1e9) / comp["rate_bps"] if n else 0.0
                    for b, n in zip(comp["done_bytes"], comp["ns"])
                )
                out[cls].append(ratio)
        return out

    stall = (
        k_of("worker", "invert", "stalls_l3_miss")
        if not smoke
        else k_of("worker", "invert", "task_clock_ns")
    )
    measured = ok_pass.get("H1") or smoke
    p1 = "SW" if smoke else "H1"
    summary["medians"] = {
        a: {
            "invert_dram_stall_cycles": statistics.median(series(a, p1, stall)),
            "invert_cycles": statistics.median(
                series(a, p1, k_of("worker", "invert", "cycles" if not smoke else "task_clock_ns"))
            ),
            "active_decoders": statistics.median(active(a)) if not smoke else None,
        }
        for a in ARMS
    }
    if not measured:
        return {
            "outcome": f"UNMEASURED: H1 scheduled share {sched.get('H1', 0):.4f} below {SCHEDULED}",
            "problems": [],
            "summary": summary,
        }

    base_s = series(POOLW9, p1, stall)
    e_ci = paired_diff_ci(series(POOL9, p1, stall), base_s)
    summary["default_excess"] = {"diff": e_ci, "class": ci_cls(e_ci)}
    if ci_cls(e_ci) != "ABOVE":
        outcome = (
            f"{'SMOKE ' if smoke else ''}VALID: GAP-NOT-REPRODUCED: the default's invert DRAM stall "
            f"over window 9 {e_ci[0] / 1e6:+.1f}M [{e_ci[1] / 1e6:+.1f}, {e_ci[2] / 1e6:+.1f}] "
            "is not resolved above zero; no aggressor arm is scored"
        )
        return {"outcome": outcome, "problems": [], "summary": summary}

    mech_ok = {p: ok_pass.get(p) and not smoke for p in ("H2", "H3")}
    act_base = statistics.median(active(POOLW9)) if not smoke else None

    default_demand_base = None
    default_demand_excess = None
    if mech_ok["H3"]:
        summary["default_mechanism"] = {
            k: (
                statistics.median(series(POOL9, "H3", per_block("invert", k))),
                statistics.median(series(POOLW9, "H3", per_block("invert", k))),
                paired_ratio_ci(
                    series(POOL9, "H3", per_block("invert", k)),
                    series(POOLW9, "H3", per_block("invert", k)),
                ),
            )
            for k in ("l2_lines_out_non_silent", "l2_pf_miss", "offcore_l3_miss_demand_rd")
        }
        dm_ref = summary["default_mechanism"]["offcore_l3_miss_demand_rd"]
        default_demand_base = dm_ref[1]
        default_demand_excess = dm_ref[0] - dm_ref[1]

    arms_out: dict[str, Any] = {}
    for a, (key, _label, comps) in AGGRESSOR_ARMS.items():
        v: dict[str, Any] = {"arm": a, "components": list(comps)}
        d = paired_diff_ci(series(a, p1, stall), base_s)
        v["dram_stall_diff"] = d
        v["share_of_default"] = d[0] / e_ci[0]
        if ci_cls(d) == "ABOVE" and v["share_of_default"] >= REPRODUCES:
            v["outcome"] = "REPRODUCES"
        elif ci_cls(d) == "ABOVE":
            v["outcome"] = "PARTIAL"
        else:
            v["outcome"] = "NO-EFFECT"

        flags: list[str] = []
        per_comp_rates = realised_per_component(a, p1)
        v["component_rate_shares"] = {
            cls: statistics.median(vals) for cls, vals in per_comp_rates.items()
        }
        min_rate = min(v["component_rate_shares"].values())
        v["realised_rate_share"] = min_rate
        if min_rate < DOSE_SHORT:
            flags.append("DOSE-SHORT")

        if not smoke:
            act = statistics.median(active(a))
            v["active_decoders"] = (act, act_base)
            if act_base and abs(act / act_base - 1) > CONCURRENCY_MATCH:
                flags.append("CONCURRENCY-SHIFTED")

        if mech_ok["H3"]:
            for k in ("l2_lines_out_non_silent", "l2_pf_miss", "offcore_l3_miss_demand_rd"):
                v[f"invert_{k}_per_block"] = (
                    statistics.median(series(a, "H3", per_block("invert", k))),
                    statistics.median(series(POOLW9, "H3", per_block("invert", k))),
                    paired_ratio_ci(
                        series(a, "H3", per_block("invert", k)),
                        series(POOLW9, "H3", per_block("invert", k)),
                    ),
                )
            l2r = v["invert_l2_lines_out_non_silent_per_block"][2][0]
            if abs(l2r - 1) > L2_CLEAN:
                flags.append("L2-POLLUTED")

            pf = v["invert_l2_pf_miss_per_block"][2]
            pf_lost = math.isfinite(pf[2]) and pf[2] < 1.0 and pf[0] <= 1.0 - PREFETCH_LOST
            if pf_lost:
                v["prefetch"] = "PREFETCH-LOST"

            dm = v["invert_offcore_l3_miss_demand_rd_per_block"]
            dm_match = False
            if (
                default_demand_base is not None
                and default_demand_excess is not None
                and default_demand_excess > 0
            ):
                dm_share = (dm[0] - default_demand_base) / default_demand_excess
                v["demand_miss_excess_share"] = dm_share
                if dm_share >= DEMAND_MISS_MATCH and math.isfinite(dm[2][1]) and dm[2][1] > 1.0:
                    dm_match = True
                    v["demand_miss"] = "DEMAND-MISS-MATCH"
            if dm_match and pf_lost:
                v["signatures"] = "BOTH-SIGNATURES"
            elif dm_match:
                v["signatures"] = "DEMAND-MISS-ONLY"
            elif pf_lost:
                v["signatures"] = "PREFETCH-ONLY"
            else:
                v["signatures"] = "NEITHER"

        if mech_ok["H2"]:
            rd = paired_ratio_ci(
                series(a, "H2", per_block("invert", "offcore_all_data_rd")),
                series(POOLW9, "H2", per_block("invert", "offcore_all_data_rd")),
            )
            v["invert_offcore_all_data_rd_ratio"] = rd
            if abs(rd[0] - 1) > L2_CLEAN and "L2-POLLUTED" not in flags:
                flags.append("L2-POLLUTED")

            comp_llc: dict[str, float] = {}
            for cls in comps:
                rl = f"aggr_{cls}"
                own = [
                    s.get(rl, {}).get("other", {}).get("llc_miss", 0) * LINE
                    for s in sums[cell(a, "H2")]
                ]
                done = []
                for r in range(rounds):
                    rec = next(
                        c for c in by[cell(a, "H2")][r]["child"]["aggressor"] if c["class"] == cls
                    )
                    done.append(sum(rec["done_bytes"]))
                comp_llc[cls] = statistics.median(
                    [o / dn if dn else float("nan") for o, dn in zip(own, done)]
                )
            v["component_llc_miss_shares"] = comp_llc
            if "cap" in comp_llc:
                v["cap_llc_miss_share"] = comp_llc["cap"]
                if comp_llc["cap"] > RESIDENT:
                    flags.append("CAP-NOT-RESIDENT")

        v["flags"] = flags
        arms_out[key] = v

    summary["arms"] = arms_out

    # Direct head-to-head paired contrasts
    contrasts: dict[str, Any] = {}
    cw_vs_rw_stall = paired_diff_ci(series(CAP6_WRITE, p1, stall), series(READ_WRITE, p1, stall))
    cw_vs_c_stall = paired_diff_ci(series(CAP6_WRITE, p1, stall), series(CAP6, p1, stall))
    contrasts["cap6+write_vs_read+write"] = {
        "dram_stall_diff": cw_vs_rw_stall,
        "class": ci_cls(cw_vs_rw_stall),
    }
    contrasts["cap6+write_vs_cap6"] = {
        "dram_stall_diff": cw_vs_c_stall,
        "class": ci_cls(cw_vs_c_stall),
    }
    if mech_ok["H3"]:
        contrasts["cap6+write_vs_read+write"]["demand_l3_miss_ratio"] = paired_ratio_ci(
            series(CAP6_WRITE, "H3", per_block("invert", "offcore_l3_miss_demand_rd")),
            series(READ_WRITE, "H3", per_block("invert", "offcore_l3_miss_demand_rd")),
        )
        contrasts["cap6+write_vs_read+write"]["l2_pf_miss_ratio"] = paired_ratio_ci(
            series(CAP6_WRITE, "H3", per_block("invert", "l2_pf_miss")),
            series(READ_WRITE, "H3", per_block("invert", "l2_pf_miss")),
        )
    summary["contrasts"] = contrasts

    label_by_key = {key: label for key, label, _ in AGGRESSOR_ARMS.values()}
    clean = [k for k, v in arms_out.items() if v["outcome"] == "REPRODUCES" and not v["flags"]]
    flagged = [k for k, v in arms_out.items() if v["outcome"] == "REPRODUCES" and v["flags"]]
    if len(clean) == 1:
        answer = f"COMBINED-COMPETITOR: {label_by_key[clean[0]]}"
    elif clean:
        top = max(clean, key=lambda k: arms_out[k]["share_of_default"])
        others = ", ".join(label_by_key[k] for k in clean if k != top)
        answer = f"COMBINED-COMPETITOR: {label_by_key[top]} (largest; also {others})"
    elif flagged:
        desc = ", ".join(f"{label_by_key[k]} ({', '.join(arms_out[k]['flags'])})" for k in flagged)
        answer = f"COMBINED-COMPETITOR-FLAGGED: {desc}"
    else:
        answer = "UNREPRODUCED"
    summary["answer"] = answer

    def fmt(k: str) -> str:
        v = arms_out[k]
        d = v["dram_stall_diff"]
        s = (
            f"{label_by_key[k]} {v['outcome']} {d[0] / 1e6:+.1f}M "
            f"[{d[1] / 1e6:+.1f}, {d[2] / 1e6:+.1f}] "
            f"({v['share_of_default']:.0%} of E), rate {v['realised_rate_share']:.2f}"
        )
        if "cap_llc_miss_share" in v:
            s += f", cap_llc {v['cap_llc_miss_share']:.3f}"
        if "invert_offcore_l3_miss_demand_rd_per_block" in v:
            m = v["invert_offcore_l3_miss_demand_rd_per_block"]
            pf = v["invert_l2_pf_miss_per_block"]
            s += f", demand L3 misses {m[0] / 1e3:.0f} vs {m[1] / 1e3:.0f} KB/block, prefetches x{pf[2][0]:.3f}"
        if "signatures" in v:
            s += f" ({v['signatures']})"
        if v["flags"]:
            s += " [" + ", ".join(v["flags"]) + "]"
        return s

    dm = summary.get("default_mechanism")
    dtxt = ""
    if dm:
        dtxt = (
            f"; default demand L3 misses {dm['offcore_l3_miss_demand_rd'][0] / 1e3:.0f} vs "
            f"{dm['offcore_l3_miss_demand_rd'][1] / 1e3:.0f} KB/block, "
            f"prefetches x{dm['l2_pf_miss'][2][0]:.3f}"
        )
    outcome = (
        f"{'SMOKE ' if smoke else ''}VALID: {answer}. Default excess (invert DRAM stall over window 9) "
        f"{e_ci[0] / 1e6:+.1f}M cycles [{e_ci[1] / 1e6:+.1f}, {e_ci[2] / 1e6:+.1f}]{dtxt}. "
        + "; ".join(fmt(k) for k in arms_out)
        + ". Scheduled: "
        + ", ".join(f"{p} {s:.4f}" for p, s in sched.items())
    )
    return {"outcome": outcome, "problems": [], "summary": summary}


def main(argv: list[str] | None = None) -> int:
    """Command line entry point."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("command", choices=("run", "score"))
    p.add_argument("out", type=Path)
    p.add_argument("--smoke", action="store_true")
    a = p.parse_args(argv)
    try:
        if a.command == "run":
            return run(a.out, smoke=a.smoke)
        return score_dir(a.out, smoke=a.smoke)
    except (InvalidRun, base.InvalidRun) as e:
        (a.out / "outcome.txt").write_text(f"INVALID: {e}\n")
        print(f"INVALID: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
