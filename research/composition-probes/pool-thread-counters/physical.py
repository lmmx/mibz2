#!/usr/bin/env python3
"""Frozen physical i9 per-thread core-counter attribution (decoder-composition--pool-thread-counters).

Registration: research/composition-probes/pool-thread-counters/README.md (frozen before data).
Recipe: `just bench-pool-thread-counters` (physical.sh). Lead 0 P1: the whole-block pool at nine
workers with the default window and with the window at 9 (the stream decoder's concurrency), and
the stream decoder, each uncounted and with one per-thread part pass
(src/phase.rs `parts`: every decoding thread's core counts over the timed decode split into
other, read, front, invert and finish), memory-controller bytes over the whole decode beside
wall. The run harness is the admission-window probe's (../pool-admission-window/physical.py at
e2791500). Diagnostic only: no production change, adoption or release gate.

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

RECIPE = "bench-pool-thread-counters"
REGISTRATION = HERE / "README.md"
POOL9, POOLW9, STREAM = "PCa0nL", "PW9Ca0nL", "Ca0nL"
ARMS = (POOL9, POOLW9, STREAM)
POOLED = (POOL9, POOLW9)
WALKS = {a: "codes" for a in ARMS}
# the part passes (src/phase.rs parts::PASSES); "" is the uncounted twin
PASSES = ("", "H1", "H2", "H3")
SMOKE_PASSES = ("", "SW")
EVENTS = {
    "H1": ("cycles", "instructions", "stalls_total", "stalls_l2_miss", "stalls_l3_miss"),
    "H2": ("cycles", "instructions", "llc_miss", "offcore_all_data_rd", "offcore_demand_rfo"),
    "H3": ("cycles", "instructions", "l2_lines_out_non_silent", "l2_pf_miss", "offcore_l3_miss_demand_rd"),
    "SW": ("task_clock_ns", "page_faults"),
}
PARTS = ("other", "read", "front", "invert", "finish")
DECODE_PARTS = ("front", "invert", "finish")
# the cycle components of H1, each a difference of its counts; they sum to cycles
COMPONENTS = {
    "dram_stall": lambda e: e["stalls_l3_miss"],
    "l3_hit_stall": lambda e: e["stalls_l2_miss"] - e["stalls_l3_miss"],
    "core_stall": lambda e: e["stalls_total"] - e["stalls_l2_miss"],
    "not_stalled": lambda e: e["cycles"] - e["stalls_total"],
}
LINE = 64


def cell(arm: str, p: str) -> str:
    """A cell's name: the arm, and its pass after a colon (none for the uncounted twin)."""
    return f"{arm}:{p}" if p else arm


def split(c: str) -> tuple[str, str]:
    """A cell's arm and pass."""
    a, _, p = c.partition(":")
    return a, p


def cells(passes: tuple[str, ...]) -> tuple[str, ...]:
    return tuple(cell(a, p) for p in passes for a in ARMS)


def workers_of(arm: str, threads: int) -> int:
    """The pool's workers at `threads` requested threads."""
    return threads - 1


def window_of(arm: str, workers: int) -> int:
    """The pool's window: 9 for PW9Ca0nL, else the default, four a worker."""
    return 9 if arm == POOLW9 else 4 * workers


# frozen thresholds (README, decision rule)
DOMINATES = 0.5  # a component holding at least half the decode-cycle gap
MORE_WORK = 0.05  # decode instructions at least 5% above the comparator's
CONCURRENCY_MATCH = 0.10  # mean active decoders within 10%: a concurrency-matched comparison
SCHEDULED = 0.995  # a counted cell's summed running time at least this share of enabled
OVERHEAD_FLAG = 1.03
CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # the i9-10900K's nominal (reference-cycle) rate
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
# perf scales the memory controller's counts; a bare count is 64-byte lines (bench/imc.py)
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

THREADS = 10
ROUNDS = 12
SEED = 20261218
TIMEOUT_S = 180.0
SMOKE_THREADS = 8
SMOKE_ROUNDS = 3

DECODED_BYTES = 838_800_784
THRESHOLD_S = 0.08388  # 10 GB/s for 838,800,784 decoded bytes
TEMP_VOID_C = 5.0
MEASUREMENT_CAP_S = 3600.0

class InvalidRun(RuntimeError):
    """A frozen precondition failed: nothing is measured or scored."""

    pass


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
    """One fresh child process with per-child rusage (as research/ideal-screen/runner.py)."""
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


def build(root: Path) -> tuple[Path, dict[str, Any]]:
    """Build the oracle child (`--locked --release`)."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    screen = base._cargo_build_artifact(
        ["cargo", "build", "--manifest-path", str(HERE / "Cargo.toml"), "--locked", "--release"],
        target_name="pool-thread-counters",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return screen, {"pool_thread_counters": {"path": str(screen), "sha256": base.sha256_file(screen)}}


def schedule(rounds: int, cells: tuple[str, ...]) -> list[list[str]]:
    """Every cell once per round, in a seeded random order (complete paired rounds)."""
    return [random.Random(SEED + r).sample(list(cells), len(cells)) for r in range(rounds)]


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


def clock_ghz(row: dict[str, Any]) -> float | None:
    """The effective clock over unhalted cycles in the timed decode: cycles / ref-cycles x TSC."""
    c = row.get("clock")
    return c["cycles"] / c["ref-cycles"] * TSC_GHZ if c else None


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
    with tempfile.TemporaryDirectory(prefix="mibz2-pool-thread-counters-") as tmp_s:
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
        rows = []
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
                    # a counted cell's perf stat counts the memory controller only: system-wide
                    # core events would take the core counters its per-thread group needs
                    sys_events = IMC_EVENTS if p else IMC_EVENTS + CLOCK_EVENTS
                    env = {k: v for k, v in os.environ.items() if k not in ("MIBZ2_PART_PASS", "MIBZ2_PHASE_PASS")}
                    if p:
                        env["MIBZ2_PART_PASS"] = p
                    with tempfile.TemporaryDirectory(prefix="ptc-perf-") as fd:
                        perf_csv = Path(fd) / "imc.csv"
                        if imc["ok"]:
                            ctl, ack = Path(fd) / "ctl", Path(fd) / "ack"
                            os.mkfifo(ctl)
                            os.mkfifo(ack)
                            cmd = [
                                "perf", "stat", "-a", "-D", "-1",
                                f"--control=fifo:{ctl},{ack}",
                                "-x,", "-o", str(perf_csv),
                                "-e", ",".join(sys_events),
                                "--", *cmd,
                                "--perf-ctl-fifo", str(ctl),
                                "--perf-ack-fifo", str(ack),
                            ]
                        res = child(cmd, TIMEOUT_S, env)
                        perf_text = perf_csv.read_text() if imc["ok"] and perf_csv.exists() else ""
                        imc_row = parse_imc(perf_text) if perf_text else None
                        clock_row = parse_clock(perf_text) if perf_text and not p else None
                    row = {"round": r, "position": pos, "cell": c, "arm": arm, "pass": p,
                           "temp_c_before": temp}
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
                    rows.append(row)
                    print(
                        f"round {r} {c:>10}: rc {res['rc']} "
                        f"wall {row['child']['wall'] if row['child'] else 'n/a'}",
                        flush=True,
                    )
        base.save_json(
            out / "measurement.json",
            {"seconds": time.monotonic() - t0, "cap_s": MEASUREMENT_CAP_S, "capped": capped},
        )
    return score_dir(out, smoke=smoke)


def decoding(name: str, arm: str) -> bool:
    """A thread that decodes blocks: a pool worker, or a stream worker (not the scanner)."""
    if arm in POOLED:
        return name.startswith("pool-")
    return name.startswith("mibz2-") and name != "mibz2-scan" and name[6:].isdigit()


def role(name: str, arm: str) -> str:
    if decoding(name, arm):
        return "worker"
    if name == "mibz2-scan":
        return "scanner"
    if name == "main":
        return "caller"
    return "other"


def part_sums(c: dict[str, Any], p: str) -> dict[str, Any]:
    """One counted child's sums by role and part: each event's count and the enabled and running
    nanoseconds, with the invert windows (one a block)."""
    names = EVENTS[p]
    out: dict[str, Any] = {}
    for t in c["parts"]["threads"]:
        rl = role(t["name"], c["arm"])
        for part, w in t["parts"].items():
            d = out.setdefault(rl, {}).setdefault(part, {k: 0 for k in names} | {"enabled_ns": 0, "running_ns": 0, "windows": 0})
            for k, v in zip(names, w["values"]):
                d[k] += v
            d["enabled_ns"] += w["enabled"]
            d["running_ns"] += w["running"]
            d["windows"] += w["windows"]
    return out


def add(ds: list[dict[str, Any]]) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for d in ds:
        for k, v in d.items():
            out[k] = out.get(k, 0) + v
    return out


def worker_decode(s: dict[str, Any]) -> dict[str, Any]:
    """The decoding threads' front, invert and finish parts together."""
    w = s.get("worker", {})
    return add([w[p] for p in DECODE_PARTS if p in w])


def validate(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> list[str]:
    """Frozen VOID checks; an empty list is a valid attempt (an unscheduled pass is not VOID: it
    is reported unmeasured)."""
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
            problems.append(f"round {r} {cname}: supplied {x['supplied']} of {lanes} four-lane blocks")
        if not smoke and lanes == 0:
            problems.append(f"round {r} {cname}: no four-lane blocks (vacuous)")
        ct = c["c_timed"]
        if ct["replay_lanes"] != lanes or ct["constructed"] != 0 or ct["replay_fallback"] != 0:
            problems.append(f"round {r} {cname}: construction not ideal, a replay fell back, or routing changed")
        if ct["replay_edge_copy_bytes"] != 0:
            problems.append(f"round {r} {cname}: scratch copy not skipped")
        workers = workers_of(a, prov["threads"])
        want_path = f"pool({workers} workers + delivering thread)" if a in POOLED else "stream"
        if c.get("timed_path") != want_path:
            problems.append(f"round {r} {cname}: timed path {c.get('timed_path')}, expected {want_path}")
        want_window = window_of(a, workers) if a in POOLED else 0
        if c.get("pool_window") != want_window:
            problems.append(f"round {r} {cname}: pool window {c.get('pool_window')}, expected {want_window}")
        if a in POOLED and c.get("candidates") != c.get("blocks"):
            problems.append(f"round {r} {cname}: {c.get('candidates')} pool candidates for {c.get('blocks')} blocks")
        if c.get("traced") is not False or c.get("per_pass") is not False or c.get("copied_bytes") != 0:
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
            problems.append(f"round {r} {cname}: {len(parts.get('events', []))} events, expected {len(EVENTS[p])}")
            continue
        names = [t["name"] for t in parts["threads"]]
        dec = [n for n in names if decoding(n, a)]
        want_dec = workers if a in POOLED else c["threads"]
        if "main" not in names or len(dec) > want_dec or not dec or len(set(names)) != len(names):
            problems.append(f"round {r} {cname}: counted threads {sorted(names)}")
        if a == STREAM and "mibz2-scan" not in names:
            problems.append(f"round {r} {cname}: the scanner did not count")
        inverts = sum(t["parts"]["invert"]["windows"] for t in parts["threads"] if decoding(t["name"], a))
        if inverts != c["blocks"]:
            problems.append(f"round {r} {cname}: {inverts} invert windows for {c['blocks']} blocks")
        if any(t["parts"][x]["windows"] for t in parts["threads"] if not decoding(t["name"], a) for x in DECODE_PARTS):
            problems.append(f"round {r} {cname}: decode parts on a thread that does not decode")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
    if len(plans) != 1:
        problems.append(f"decoder plan differs between children: {sorted(plans)}")
    return problems


def decode_bytes(row: dict[str, Any]) -> float | None:
    """Idle-corrected memory-controller bytes over the timed decode, or None if not valid."""
    m, idle = row.get("imc"), row.get("imc_idle")
    if not m or not idle:
        return None
    if any(e["enabled_pct"] is not None and e["enabled_pct"] < 99.5 for e in m.values()):
        return None
    total = sum(e["bytes"] for e in m.values())
    return total - idle["rate_bps"] * row["child"]["wall"]


def event_bytes(row: dict[str, Any], event: str) -> float | None:
    """One memory-controller event's bytes over the timed decode, less that event's idle rate
    times the wall, or None if not valid."""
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
    if ci is None or any(not math.isfinite(x) for x in ci):
        return "UNMEASURED"
    return "ABOVE" if ci[1] > zero else ("BELOW" if ci[2] < zero else "UNRESOLVED")


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule over every row."""
    problems = validate(rows, prov, smoke=smoke)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    rounds = prov["rounds"]
    all_cells = tuple(prov["cells"])
    passes = tuple(prov["passes"])
    by = {c: [None] * rounds for c in all_cells}
    for row in rows:
        by[row["cell"]][row["round"]] = row
    wall = {c: [by[c][r]["child"]["wall"] for r in range(rounds)] for c in all_cells}
    temps = [row["temp_c_before"] for row in rows if row["temp_c_before"] is not None]
    by_cell_temp = {c: [by[c][r]["temp_c_before"] for r in range(rounds) if by[c][r]["temp_c_before"] is not None] for c in all_cells}
    if temps:
        med = {c: statistics.median(v) for c, v in by_cell_temp.items() if v}
        lo, hi = min(med.values()), max(med.values())
        if hi - lo > TEMP_VOID_C:
            return {"outcome": f"VOID: cell median package temperatures span {hi - lo:.1f} C",
                    "problems": ["temperature"], "summary": {}}
    dbytes = {c: [decode_bytes(by[c][r]) for r in range(rounds)] for c in all_cells}
    summary: dict[str, Any] = {"threshold_s": THRESHOLD_S, "cells": {}, "imc": prov.get("imc")}
    for c in all_cells:
        ok = all(v is not None for v in dbytes[c])
        summary["cells"][c] = {
            "median_wall_s": statistics.median(wall[c]),
            "median_decode_bytes": statistics.median(dbytes[c]) if ok else None,
            "median_clock_ghz": median_or_none([clock_ghz(by[c][r]) for r in range(rounds)]) if not split(c)[1] else None,
        }
    # walls: the uncounted arms against each other (context; the +27% question is about core time)
    walls = {
        "poolw9_vs_pool9": paired_ratio_ci(wall[POOLW9], wall[POOL9]),
        "stream_vs_pool9": paired_ratio_ci(wall[STREAM], wall[POOL9]),
        "stream_vs_poolw9": paired_ratio_ci(wall[STREAM], wall[POOLW9]),
    }
    overhead = {cell(a, p): paired_ratio_ci(wall[cell(a, p)], wall[a]) for a in ARMS for p in passes if p}
    summary["walls"] = walls
    summary["overhead"] = overhead
    summary["overhead_flagged"] = [c for c, ci in overhead.items() if ci[0] > OVERHEAD_FLAG]

    # per counted cell and round: sums by role and part
    sums = {cell(a, p): [part_sums(by[cell(a, p)][r]["child"], p) for r in range(rounds)] for a in ARMS for p in passes if p}
    sched = {}
    for p in passes:
        if not p:
            continue
        en = run_ = 0
        for a in ARMS:
            for s in sums[cell(a, p)]:
                for rl in s.values():
                    for d in rl.values():
                        en += d["enabled_ns"]
                        run_ += d["running_ns"]
        sched[p] = run_ / en if en else 0.0
    summary["scheduled_share"] = sched
    ok_pass = {p: sched.get(p, 0) >= SCHEDULED for p in passes if p}

    def series(a: str, p: str, f) -> list[float]:
        return [f(s) for s in sums[cell(a, p)]]

    def dec(k: str):
        return lambda s: worker_decode(s).get(k, 0)

    def part_k(rl: str, part: str, k: str):
        return lambda s: s.get(rl, {}).get(part, {}).get(k, 0)

    # contention: the default window against window 9, both pools at nine workers (primary);
    # matched: window 9 against the stream at about the same active decoders; context: the
    # default against the stream (the +27%, concurrency confounded)
    pairs = {"contention": (POOL9, POOLW9), "matched": (POOLW9, STREAM), "context": (POOL9, STREAM)}
    comparisons: dict[str, Any] = {}
    medians: dict[str, Any] = {}
    for p in passes:
        if not p or p == "SW" and not smoke:
            continue
        for a in ARMS:
            m = medians.setdefault(a, {})
            for k in EVENTS[p] + ("enabled_ns",):
                m[f"{p}.decode.{k}"] = statistics.median(series(a, p, dec(k)))
                for rl in ("worker", "scanner", "caller"):
                    for part in PARTS:
                        v = series(a, p, part_k(rl, part, k))
                        if any(v):
                            m[f"{p}.{rl}.{part}.{k}"] = statistics.median(v)
    for name, (x, y) in pairs.items():
        cmp_: dict[str, Any] = {}
        for p in passes:
            if not p or not ok_pass.get(p):
                continue
            for k in EVENTS[p] + ("enabled_ns",):
                d = paired_diff_ci(series(x, p, dec(k)), series(y, p, dec(k)))
                cmp_[f"{p}.decode.{k}"] = {"diff": d, "class": ci_cls(d), "ratio": paired_ratio_ci(series(x, p, dec(k)), series(y, p, dec(k)))}
                for part in DECODE_PARTS + ("read", "other"):
                    xs, ys = series(x, p, part_k("worker", part, k)), series(y, p, part_k("worker", part, k))
                    if any(xs) or any(ys):
                        d = paired_diff_ci(xs, ys)
                        cmp_[f"{p}.worker.{part}.{k}"] = {"diff": d, "class": ci_cls(d)}
        comparisons[name] = cmp_
    summary["medians"] = medians
    summary["comparisons"] = comparisons

    # THE VERDICT (README, decision rule): the decode-cycle gap of the pool's nine workers over the
    # stream's workers (H1), split into its four cycle components
    verdicts: dict[str, Any] = {}
    # mean active decoders per counted cell: the decoding threads' on-CPU time in the decode
    # parts (a per-thread group's enabled time runs only while its thread runs) over the wall
    def active(a: str, p: str) -> list[float]:
        return [worker_decode(s).get("enabled_ns", 0) / (by[cell(a, p)][r]["child"]["wall"] * 1e9)
                for r, s in enumerate(sums[cell(a, p)])]
    act = {a: statistics.median(active(a, "H1")) for a in ARMS} if "H1" in passes else {}
    summary["active_decoders_H1"] = act
    for name in ("contention", "matched", "context"):
        x, y = pairs[name]
        v: dict[str, Any] = {}
        if act:
            v["active_decoders"] = (act[x], act[y])
            v["concurrency_matched"] = abs(act[x] / act[y] - 1) <= CONCURRENCY_MATCH if act[y] else False
        if not ok_pass.get("H1"):
            v["outcome"] = "UNMEASURED"
            v["why"] = f"H1 scheduled share {sched.get('H1', 0):.4f} below {SCHEDULED}"
            verdicts[name] = v
            continue
        dc = paired_diff_ci(series(x, "H1", dec("cycles")), series(y, "H1", dec("cycles")))
        v["cycles_diff"] = dc
        if ci_cls(dc) != "ABOVE":
            v["outcome"] = "GAP-NOT-REPRODUCED"
            v["why"] = f"{x}'s decode cycles are not resolved above {y}'s"
        else:
            comp = {}
            for k, f in COMPONENTS.items():
                xs = [f(worker_decode(s)) for s in sums[cell(x, "H1")]]
                ys = [f(worker_decode(s)) for s in sums[cell(y, "H1")]]
                d = paired_diff_ci(xs, ys)
                comp[k] = {"diff": d, "class": ci_cls(d), "share": d[0] / dc[0]}
            v["components"] = comp
            top = max(comp, key=lambda k: comp[k]["share"])
            if comp[top]["share"] >= DOMINATES and comp[top]["class"] == "ABOVE":
                v["outcome"] = top.upper().replace("_", "-") + "-DOMINATES"
            else:
                v["outcome"] = "MIXED"
            by_part = {}
            for part in DECODE_PARTS:
                d = paired_diff_ci(series(x, "H1", part_k("worker", part, "cycles")), series(y, "H1", part_k("worker", part, "cycles")))
                by_part[part] = {"diff": d, "class": ci_cls(d), "share": d[0] / dc[0]}
            v["parts"] = by_part
            v["largest_part"] = max(by_part, key=lambda k: by_part[k]["share"])
        di = paired_ratio_ci(series(x, "H1", dec("instructions")), series(y, "H1", dec("instructions")))
        v["instructions_ratio"] = di
        v["more_work"] = math.isfinite(di[1]) and di[1] > 1 + MORE_WORK
        if name == "matched" and v.get("outcome") not in ("UNMEASURED",) and not v.get("concurrency_matched"):
            v["outcome"] = "CONCURRENCY-UNMATCHED (" + v.get("outcome", "") + ")"
        verdicts[name] = v
    summary["verdicts"] = verdicts

    # traffic attribution (H2, H3): core-counted lines by role and part, against the memory
    # controller's whole-decode bytes (never assigned by the controller itself)
    traffic: dict[str, Any] = {}
    for a in ARMS:
        t: dict[str, Any] = {}
        for p, k in (("H2", "llc_miss"), ("H2", "offcore_all_data_rd"), ("H2", "offcore_demand_rfo"),
                     ("H3", "l2_lines_out_non_silent"), ("H3", "offcore_l3_miss_demand_rd")):
            if not ok_pass.get(p):
                continue
            tot = statistics.median(series(a, p, lambda s: sum(d.get(k, 0) for rl in s.values() for d in rl.values())))
            per = {}
            for rl in ("worker", "scanner", "caller"):
                for part in PARTS:
                    v_ = statistics.median(series(a, p, part_k(rl, part, k)))
                    if v_:
                        per[f"{rl}.{part}"] = {"lines": v_, "bytes": v_ * LINE, "share": v_ / tot if tot else None}
            t[k] = {"lines": tot, "bytes": tot * LINE, "by_part": per}
        imc_b = summary["cells"].get(cell(a, "H2"), {}).get("median_decode_bytes")
        t["imc_bytes_in_H2_cells"] = imc_b
        traffic[a] = t
    summary["traffic"] = traffic

    tag = "SMOKE " if smoke else ""
    def fmt_v(name: str) -> str:
        v = verdicts[name]
        if v["outcome"] in ("UNMEASURED",):
            return f"{name}: UNMEASURED ({v['why']})"
        s = f"{name}: {v['outcome']}"
        if "active_decoders" in v:
            s += f", active decoders {v['active_decoders'][0]:.2f} vs {v['active_decoders'][1]:.2f}"
        if "cycles_diff" in v:
            d = v["cycles_diff"]
            s += f", decode cycles {d[0] / 1e6:+.1f}M [{d[1] / 1e6:+.1f}, {d[2] / 1e6:+.1f}]"
        if "components" in v:
            s += " (" + ", ".join(f"{k} {c['share']:.0%}" for k, c in v["components"].items()) + ")"
            s += f", largest part {v['largest_part']} ({v['parts'][v['largest_part']]['share']:.0%})"
        ir = v["instructions_ratio"]
        s += f", instructions x{ir[0]:.3f} [{ir[1]:.3f}, {ir[2]:.3f}]" + (" MORE-WORK" if v["more_work"] else "")
        return s
    llc = lambda a: traffic[a].get("llc_miss", {}).get("bytes")
    tr = "; ".join(f"{a}: LLC-miss {llc(a) / 1e9:.3f} GB" + (f" (IMC {traffic[a]['imc_bytes_in_H2_cells'] / 1e9:.3f} GB)" if traffic[a]["imc_bytes_in_H2_cells"] else "")
                   for a in ARMS if llc(a) is not None)
    wl = "; ".join(f"{k} {v[0]:.4f} [{v[1]:.4f}, {v[2]:.4f}]" for k, v in walls.items())
    outcome = (
        f"{tag}VALID: " + "; ".join(fmt_v(n) for n in verdicts)
        + f". Traffic: {tr or 'unmeasured'}. Walls (uncounted): {wl}. Scheduled: "
        + ", ".join(f"{p} {s:.4f}" for p, s in sched.items())
        + (f". Overhead flagged: {summary['overhead_flagged']}" if summary["overhead_flagged"] else "")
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
