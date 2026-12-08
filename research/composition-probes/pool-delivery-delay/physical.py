#!/usr/bin/env python3
"""Frozen physical i9 pool delivery-delay test (decoder-composition--pool-delivery-delay; lead 0's
discriminating test B).

Registration: research/composition-probes/pool-delivery-delay/README.md (frozen before data).
Recipe: `just bench-pool-delivery-delay` (physical.sh). The admission-window scorer
(../pool-admission-window/physical.py at e2791500) with nine pool workers and the default window
throughout, the stream decoder dropped, each finished block's delivery delayed by 0, 0.25, 1 or
2.5 ms with workers admitted from the frontier, and the decision rule in the registration.
Diagnostic only: no production change, adoption or release gate.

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

RECIPE = "bench-pool-delivery-delay"
REGISTRATION = HERE / "README.md"
# the paired control: frontier admission, seeded buffers, no delay
CONTROL = "PD0Ca0nL"
# the production pool at the default window: context for the probe's own mode, never the control
ANCHOR = "PCa0nL"
DELAYED = ("PD250Ca0nL", "PD1000Ca0nL", "PD2500Ca0nL")
UNTRACED_POOL = (ANCHOR, CONTROL) + DELAYED
ORACLE_ARMS = UNTRACED_POOL + tuple(a + "t" for a in UNTRACED_POOL)
ARMS = ORACLE_ARMS
WALKS = {a: "codes" for a in ARMS}
SKIP_COPY = ARMS
LEND = ARMS
NO_PER_PASS = ARMS
CANDIDATES = ARMS
TRACED = tuple(a + "t" for a in UNTRACED_POOL)
POOLED = UNTRACED_POOL + TRACED
WORKERS = 9  # pool workers at the frozen ten requested threads
# each arm's delivery delay in ns (None: the production pool, admitted from the block being
# delivered, no seeded buffers)
DELAYS = {ANCHOR: None, CONTROL: 0, "PD250Ca0nL": 250_000, "PD1000Ca0nL": 1_000_000,
          "PD2500Ca0nL": 2_500_000}
SEED_BUFFERS = 160  # the delay arms' buffers, allocated and touched before the clock


def window_of(arm: str, workers: int) -> int:
    """The pool's window: the default, four a worker, in every arm."""
    return 4 * workers


def delay_of(arm: str) -> int | None:
    """An arm's delivery delay in ns, or None for the production pool."""
    return DELAYS[arm.removesuffix("t")]


# frozen test-B thresholds (README, decision rule)
SAME_CONCURRENCY = 0.05  # mean active decoders within 5% of the control's: concurrency held
SAME_BUSY = 0.05  # mean busy workers (reading or decoding) within 5%: admission held
WAITING_CHANGED = 0.25  # mean bytes waiting at least 25% above the control's: waiting varied
DELAY_REALISED = 0.8  # median hold at least the control's plus 0.8 x the delay
FRESH_SHARE = 0.01  # fresh output bytes in a delay arm above 1% of the output: not clean
ONE_MS_CORE_NS = WORKERS * 1_000_000  # one ms of wall at nine busy workers, in core-ns
STAT_NAMES = ("fresh_outputs", "reused_outputs", "fresh_output_bytes", "grown_output_bytes",
              "recycled_outputs", "dropped_outputs", "peak_held_blocks", "peak_held_bytes",
              "passed_results", "symbol_growths", "symbol_growth_bytes")
# frozen thresholds (README, decision rule)
PILEUP_WINDOW_WAIT = 0.10
ALLOC_SHARE = 0.10
DELIVERY_BUSY = 0.85
CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # the i9-10900K's nominal (reference-cycle) rate
CORES = 10
# frozen thresholds (README, decision rule)
OVERHEAD_FLAG = 1.03
SCAN_BUSY_WORK = 0.85
STARVE_OTHER_WORK = 0.2
STARVE_OTHER_DELIVERY = 0.5
STARVE_DELIVERY_FLOOR = 0.05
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
RECEIPT_SC_S = 0.10871  # frontier/model/receipt.json, ideal S and C together
TEMP_VOID_C = 5.0
CROSS_ROUND_SHARE = 2 / 3
MEASUREMENT_CAP_S = 3000.0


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


def child(cmd: list[str], timeout: float) -> dict[str, Any]:
    """One fresh child process with per-child rusage (as research/ideal-screen/runner.py)."""
    with tempfile.TemporaryFile() as out_f, tempfile.TemporaryFile() as err_f:
        proc = subprocess.Popen(cmd, stdout=out_f, stderr=err_f, start_new_session=True)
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
        target_name="pool-delivery-delay",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return screen, {"oracle_nocopy": {"path": str(screen), "sha256": base.sha256_file(screen)}}


def schedule(rounds: int) -> list[list[str]]:
    """Every arm once per round, in a seeded random order (complete paired rounds)."""
    return [random.Random(SEED + r).sample(list(ARMS), len(ARMS)) for r in range(rounds)]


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


def states(marks: list[list[Any]], table: dict[str, str], start: str, end_ns: int) -> list:
    """A thread's state intervals `(state, t0, t1)` from its marks: each mark of a kind in
    `table` switches the state; the thread starts in `start` and its last state runs to its
    ThreadEnd (or `end_ns`)."""
    out, cur, t = [], start, None
    for ns, kind, *_ in marks:
        if kind == "ThreadStart":
            cur, t = start, ns
            continue
        if t is None:
            continue
        if kind == "ThreadEnd":
            out.append((cur, t, ns))
            return out
        if kind in table:
            out.append((cur, t, ns))
            cur, t = table[kind], ns
    if t is not None:
        out.append((cur, t, end_ns))
    return out


SCANNER = {
    "SlotWait": "slot",
    "SlotGot": "scan",
    "InputWait": "input",
    "InputGot": "scan",
    "InputEnd": "scan",
    "Issued": "send",
    "Enqueued": "other",
}
WORKER = {"JobLock": "wait", "JobGot": "work", "Ready": "other"}
READER = {"ReadWait": "wait", "Taken": "busy"}


def overlap(iv: list, other: list) -> dict[str, int]:
    """For each state in `other`, the time `iv`'s intervals overlap it."""
    out: dict[str, int] = {}
    for _, a0, a1 in iv:
        for st, b0, b1 in other:
            d = min(a1, b1) - max(a0, b0)
            if d > 0:
                out[st] = out.get(st, 0) + d
    return out


def timeline_summary(child: dict[str, Any]) -> dict[str, Any]:
    """The frozen decomposition of one traced pool decode (README, decision rule): time-weighted
    means over the timed decode of blocks being read (JobGot to DecodeStart), being decoded
    (DecodeStart to DecodeEnd), finished and waiting for delivery (Ready to Taken, by blocks and
    by their decoded bytes) and resident (JobGot to Taken)."""
    wall = int(child["wall"] * 1e9)
    window = child["pool_window"]
    sizes = child.get("block_sizes") or []
    tl = {t["name"]: t["marks"] for t in child["timeline"]}
    workers = {n: m for n, m in tl.items() if n.startswith("pool-")}
    wst = {n: states(m, {"SlotWait": "window", "SlotGot": "other", "JobGot": "work", "Ready": "other"}, "other", wall) for n, m in workers.items()}
    reader = states(tl.get("main", []), {"ReadWait": "wait", "Taken": "busy"}, "busy", wall)
    # (only the timed decode counts: a thread's marks can run past it, the calling thread's into
    # the wait for the workers' marks)
    tot = lambda iv, st: sum(max(0, min(b, wall) - max(a, 0)) for s_, a, b in iv if s_ == st)
    got, ready, dstart, dend = {}, {}, {}, {}
    for m in workers.values():
        for ns, kind, place, *_ in m:
            if kind == "JobGot":
                got[place] = ns
            elif kind == "Ready":
                ready[place] = ns
            elif kind == "DecodeStart":
                dstart[place] = ns
            elif kind == "DecodeEnd":
                dend[place] = ns
    taken = {m[2]: m[0] for m in tl.get("main", []) if m[1] == "Taken"}
    holds = sorted(taken[p] - ready[p] for p in ready if p in taken)
    # held blocks over time: +1 when ready, -1 when taken; bytes likewise, each block's decoded
    # bytes from the child's delivery-order sizes (candidate i is block i: every candidate is a
    # block, checked by the child and by `validate`)
    size = lambda p: sizes[p] if 0 <= p < len(sizes) else 0
    ev = sorted([(ready[p], 1, size(p)) for p in ready if p in taken] + [(taken[p], -1, -size(p)) for p in ready if p in taken])
    held, held_b, peak_b, t0, half = 0, 0, 0, 0, 0
    for t, d, b in ev:
        if held >= window / 2:
            half += t - t0
        held, held_b, t0 = held + d, held_b + b, t
        peak_b = max(peak_b, held_b)
    waiting_byte_ns = sum(size(p) * (taken[p] - ready[p]) for p in ready if p in taken)
    resident_ns = sum(taken[p] - got[p] for p in got if p in taken)
    decodes = sorted(dend[p] - dstart[p] for p in dstart if p in dend)
    reads = [dstart[p] - got[p] for p in dstart if p in got]
    q = lambda v, f: v[min(len(v) - 1, int(f * len(v)))] if v else None
    span = max(1, min(wall, max(ready.values()))) if ready else wall
    starts = [m[0][0] for m in workers.values() if m and m[0][1] == "ThreadStart"]
    return {
        "wall_ns": wall,
        "workers": len(workers),
        "blocks_got": len(got),
        "blocks_ready": len(ready),
        "blocks_taken": len(taken),
        "discovery_ns": min(starts) if starts else None,
        "worker_work_ns": sum(tot(w, "work") for w in wst.values()),
        "worker_window_wait_ns": sum(tot(w, "window") for w in wst.values()),
        "reader_wait_ns": tot(reader, "wait"),
        "reader_busy_ns": tot(reader, "busy"),
        "hold_sum_ns": sum(holds),
        "hold_median_ns": q(holds, 0.5),
        "hold_p90_ns": q(holds, 0.9),
        "hold_max_ns": holds[-1] if holds else None,
        "mean_held_blocks": sum(holds) / wall,
        "mean_waiting_bytes": waiting_byte_ns / wall,
        "peak_waiting_bytes": peak_b,
        "mean_active_decoders": sum(decodes) / wall,
        "mean_active_readers": sum(reads) / wall,
        "mean_busy_workers": (sum(decodes) + sum(reads)) / wall,
        # (over the working span, the timed decode to its last ready block: a delayed arm's
        # deliveries run on past it with nothing left to decode, which would dilute a mean over
        # the whole wall by up to the delay)
        "span_ns": span,
        "span_active_decoders": sum(decodes) / span,
        "span_busy_workers": (sum(decodes) + sum(reads)) / span,
        "mean_resident_blocks": resident_ns / wall,
        "time_half_window_held_ns": half,
        "read_sum_ns": sum(reads),
        "decode_sum_ns": sum(decodes),
        "decode_median_ns": q(decodes, 0.5),
        "decode_p99_ns": q(decodes, 0.99),
        "decode_max_ns": decodes[-1] if decodes else None,
        "last_ready_ns": max(ready.values()) if ready else None,
        "last_taken_ns": max(taken.values()) if taken else None,
    }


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
    with tempfile.TemporaryDirectory(prefix="mibz2-pool-delivery-delay-") as tmp_s:
        tmp = Path(tmp_s)
        corpus = (
            base.materialize_smoke_corpus(tmp)
            if smoke
            else base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
        )
        ref = base.reference_decompress(corpus)
        if not smoke and ref["out"] != DECODED_BYTES:
            raise InvalidRun(f"wikidata x4 decodes to {ref['out']} bytes")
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
            "imc": imc,
            "corpus_sha256": base.sha256_file(corpus),
            "reference": ref,
            "binaries": bins,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        order = schedule(rounds)
        rows = []
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for r, arms in enumerate(order):
                if capped:
                    break
                for pos, arm in enumerate(arms):
                    if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                        capped = True
                        print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                        break
                    cmd = [str(screen), str(corpus), str(threads), arm, ref["sha256"]]
                    idle = imc_idle() if imc["ok"] else None
                    temp = package_temp_c()
                    with tempfile.TemporaryDirectory(prefix="lend-perf-") as fd:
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
                                ",".join(IMC_EVENTS + CLOCK_EVENTS),
                                "--",
                                *cmd,
                                "--perf-ctl-fifo",
                                str(ctl),
                                "--perf-ack-fifo",
                                str(ack),
                            ]
                        res = child(cmd, TIMEOUT_S)
                        perf_text = perf_csv.read_text() if imc["ok"] and perf_csv.exists() else ""
                        imc_row = parse_imc(perf_text) if perf_text else None
                        clock_row = parse_clock(perf_text) if perf_text else None
                    row = {"round": r, "position": pos, "arm": arm, "temp_c_before": temp}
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
                        f"round {r} {arm:>6}: rc {res['rc']} "
                        f"wall {row['child']['wall'] if row['child'] else 'n/a'}",
                        flush=True,
                    )
        base.save_json(
            out / "measurement.json",
            {"seconds": time.monotonic() - t0, "cap_s": MEASUREMENT_CAP_S, "capped": capped},
        )
    return score_dir(out, smoke=smoke)


def validate(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> list[str]:
    """Frozen VOID checks; an empty list is a valid attempt."""
    problems = []
    rounds = prov["rounds"]
    expected = {(r, a) for r in range(rounds) for a in ARMS}
    seen = {}
    for row in rows:
        key = (row["round"], row["arm"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} rows")
        return problems
    ref = prov["reference"]
    plans = set()
    copied = {}
    for (r, a), row in sorted(seen.items()):
        c = row["child"]
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"round {r} {a}: failed child")
            continue
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"]:
            problems.append(f"round {r} {a}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"round {r} {a}: invalid wall")
        plans.add((c["threads"], c["window"], c["lazy"], c["service"], c["pipelined"]))
        x = c["crossing"]
        lanes = c["c_record"]["walk_lanes"]
        if x["walk"] != WALKS[a]:
            problems.append(f"round {r} {a}: walk {x['walk']}")
        if x["missing"] or x["bad"] or x["record_refused"]:
            problems.append(f"round {r} {a}: supplied information missing or inconsistent {x}")
        if x["supplied"] != (0 if WALKS[a] == "shipped" else lanes):
            problems.append(f"round {r} {a}: supplied {x['supplied']} of {lanes} four-lane blocks")
        if not smoke and lanes == 0:
            problems.append(f"round {r} {a}: no four-lane blocks (vacuous)")
        ct = c["c_timed"]
        if ct["replay_lanes"] != lanes or ct["constructed"] != 0 or ct["replay_fallback"] != 0:
            problems.append(
                f"round {r} {a}: construction not ideal, a replay fell back, or routing changed"
            )
        copied.setdefault(a, set()).add(ct["replay_edge_copy_bytes"])
        workers = prov["threads"] - 1
        want_path = f"pool({workers} workers + delivering thread)" if a in POOLED else "stream"
        if c.get("timed_path") != want_path:
            problems.append(f"round {r} {a}: timed path {c.get('timed_path')}, expected {want_path}")
        want_window = window_of(a, workers) if a in POOLED else 0
        if c.get("pool_window") != want_window:
            problems.append(f"round {r} {a}: pool window {c.get('pool_window')}, expected {want_window}")
        d = delay_of(a)
        want = (-1, 0, "delivery") if d is None else (d, SEED_BUFFERS, "frontier")
        got = (c.get("delay_ns"), c.get("seed_buffers"), c.get("admission"))
        if got != want:
            problems.append(f"round {r} {a}: delay, seed and admission {got}, expected {want}")
        sizes = c.get("block_sizes")
        if a in TRACED:
            if not isinstance(sizes, list) or len(sizes) != c.get("blocks") or sum(sizes) != c.get("out"):
                problems.append(f"round {r} {a}: delivered block sizes missing or inconsistent")
        elif sizes != []:
            problems.append(f"round {r} {a}: block sizes recorded in an untraced arm")
        if a in POOLED and c.get("candidates") != c.get("blocks"):
            problems.append(f"round {r} {a}: {c.get('candidates')} pool candidates for {c.get('blocks')} blocks")
        if not c.get("layout"):
            problems.append(f"round {r} {a}: no thread layout recorded")
        if c.get("traced") is not (a in TRACED):
            problems.append(f"round {r} {a}: traced {c.get('traced')}, wrong for the arm")
        elif a in TRACED:
            try:
                t = timeline_summary(c)
                n = c["blocks"]
                if not (t["blocks_got"] == t["blocks_ready"] == t["blocks_taken"] == n):
                    problems.append(f"round {r} {a}: timeline incomplete {t['blocks_got']}/{t['blocks_ready']}/{t['blocks_taken']} of {n} blocks")
                if len(c.get("pool_stats") or []) != len(STAT_NAMES):
                    problems.append(f"round {r} {a}: pool counters missing")
            except (KeyError, TypeError, ValueError) as e:
                problems.append(f"round {r} {a}: timeline unreadable ({e})")
        if c.get("per_pass") is not (a not in NO_PER_PASS):
            problems.append(f"round {r} {a}: per-byte count {c.get('per_pass')}, wrong for the arm")
        want = 0 if a in LEND else c["out"]
        if c.get("copied_bytes") != want:
            problems.append(
                f"round {r} {a}: reader copied {c.get('copied_bytes')} B, expected {want}"
            )
    for a in ARMS:
        vals = copied.get(a, set())
        if a in SKIP_COPY:
            if vals != {0}:
                problems.append(f"{a}: scratch copy not skipped ({sorted(vals)} B)")
        elif len(vals) != 1 or not next(iter(vals)):
            problems.append(f"{a}: scratch copy bytes {sorted(vals)}, expected one positive count")
    kept = {v for a in ARMS if a not in SKIP_COPY for v in copied.get(a, set())}
    if len(kept) > 1:
        problems.append(f"copying arms copy different byte counts {sorted(kept)}")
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
    print(json.dumps(res["summary"], indent=1))
    print(res["outcome"])
    return 0


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule over every row."""
    problems = validate(rows, prov, smoke=smoke)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    rounds = prov["rounds"]
    by = {a: [None] * rounds for a in ARMS}
    for row in rows:
        by[row["arm"]][row["round"]] = row
    wall = {a: [by[a][r]["child"]["wall"] for r in range(rounds)] for a in ARMS}
    temps = {a: [by[a][r]["temp_c_before"] for r in range(rounds)] for a in ARMS}
    dbytes = {a: [decode_bytes(by[a][r]) for r in range(rounds)] for a in ARMS}
    bytes_ok = all(v is not None for a in ARMS for v in dbytes[a])
    summary: dict[str, Any] = {"threshold_s": THRESHOLD_S, "arms": {}, "imc": prov.get("imc")}
    for a in ARMS:
        ct = [by[a][r]["child"]["c_timed"] for r in range(rounds)]
        known = [t for t in temps[a] if t is not None]
        summary["arms"][a] = {
            "median_wall_s": statistics.median(wall[a]),
            "rounds_at_or_below_threshold": sum(w <= THRESHOLD_S for w in wall[a]),
            "ratio_vs_control": paired_ratio_ci(wall[a], wall[CONTROL]),
            "median_clock_ghz": median_or_none([clock_ghz(by[a][r]) for r in range(rounds)]),
            "median_replay_walk_ns": statistics.median(c["replay_walk_ns"] for c in ct),
            "median_replay_edge_copy_ns": statistics.median(c["replay_edge_copy_ns"] for c in ct),
            "replay_edge_copy_bytes": ct[0]["replay_edge_copy_bytes"],
            "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok else None,
            "median_temp_c_before": statistics.median(known) if known else None,
        }
    t_ctl = summary["arms"][CONTROL]["median_temp_c_before"]
    void = [
        f"{a} median package temperature differs from the control by more than 5 C"
        for a in ARMS
        if summary["arms"][a]["median_temp_c_before"] is not None
        and t_ctl is not None
        and abs(summary["arms"][a]["median_temp_c_before"] - t_ctl) > TEMP_VOID_C
    ]
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}

    # The comparisons (README, decision rule): each untraced arm against the zero-delay control,
    # wall and memory-controller bytes over the whole decode (reads and writes also apart), never
    # assigned to a phase. A delayed arm's last block is delivered up to its delay late, so its
    # wall is also compared with the delay taken off
    cls_w = lambda ci: "FASTER" if ci[2] < 1 else ("SLOWER" if ci[1] > 1 else "WALL-UNRESOLVED")
    cls_b = lambda ci: ("TRAFFIC-UNMEASURED" if ci is None else
                        "LESS-TRAFFIC" if ci[2] < 0 else ("MORE-TRAFFIC" if ci[1] > 0 else "TRAFFIC-UNRESOLVED"))
    rw = {a: {e: [event_bytes(by[a][r], e) for r in range(rounds)] for e in IMC_EVENTS} for a in ARMS}
    rw_ok = all(v is not None for a in ARMS for e in IMC_EVENTS for v in rw[a][e])
    verdict = {}
    for a in (ANCHOR,) + DELAYED:
        d_s = (delay_of(a) or 0) / 1e9
        ci_w = paired_ratio_ci(wall[a], wall[CONTROL])
        ci_n = paired_ratio_ci([w - d_s for w in wall[a]], wall[CONTROL])
        ci_b = paired_diff_ci(dbytes[a], dbytes[CONTROL]) if bytes_ok else None
        verdict[a] = {
            "delay_ns": delay_of(a),
            "wall": cls_w(ci_w),
            "wall_ratio": ci_w,
            "wall_less_delay": cls_w(ci_n),
            "wall_less_delay_ratio": ci_n,
            "ms_moved": (statistics.median(wall[CONTROL]) - statistics.median(wall[a])) * 1e3,
            "bytes": cls_b(ci_b),
            "bytes_diff": ci_b,
            "reads_diff": paired_diff_ci(rw[a][IMC_EVENTS[0]], rw[CONTROL][IMC_EVENTS[0]]) if rw_ok else None,
            "writes_diff": paired_diff_ci(rw[a][IMC_EVENTS[1]], rw[CONTROL][IMC_EVENTS[1]]) if rw_ok else None,
        }
    # Test B (traced arms, paired by round at nine workers): does the delay move only waiting?
    keys = ("worker_work_ns", "read_sum_ns", "decode_sum_ns", "decode_median_ns", "mean_held_blocks",
            "mean_waiting_bytes", "peak_waiting_bytes", "mean_active_decoders", "mean_active_readers",
            "mean_busy_workers", "span_active_decoders", "span_busy_workers", "span_ns", "mean_resident_blocks", "hold_median_ns", "hold_p90_ns",
            "worker_window_wait_ns", "reader_busy_ns", "wall_ns")
    tls = {a: [timeline_summary(by[a][r]["child"]) for r in range(rounds)] for a in TRACED}
    expl = {a: {k: statistics.median(x[k] for x in tls[a]) for k in keys} for a in TRACED}
    fresh = {a: statistics.median(by[a][r]["child"]["pool_stats"][2] for r in range(rounds)) for a in TRACED}
    over = {a + "t": paired_ratio_ci(wall[a + "t"], wall[a]) for a in UNTRACED_POOL}
    ctl_t = CONTROL + "t"
    rel = lambda a, k: expl[a][k] / expl[ctl_t][k] - 1 if expl[ctl_t][k] else float("nan")
    decode_diff = {a: paired_diff_ci([x["decode_sum_ns"] for x in tls[a]], [x["decode_sum_ns"] for x in tls[ctl_t]])
                   for a in TRACED if a != ctl_t}
    out_bytes = by[CONTROL][0]["child"]["out"]
    arms_b = {}
    for u in DELAYED:
        a = u + "t"
        dec, busy = rel(a, "span_active_decoders"), rel(a, "span_busy_workers")
        # concurrency held: active decoders within 5%; or, with admission held (busy workers
        # within 5%), active decoders higher only because each decode took longer, the delay's
        # own effect rather than throttling
        conc = abs(dec) <= SAME_CONCURRENCY or (
            dec > 0 and abs(busy) <= SAME_BUSY and decode_diff[a][0] > 0)
        realised = expl[a]["hold_median_ns"] >= expl[ctl_t]["hold_median_ns"] + DELAY_REALISED * delay_of(a)
        varied = rel(a, "mean_waiting_bytes") >= WAITING_CHANGED
        clean = fresh[a] <= FRESH_SHARE * out_bytes
        dw = expl[a]["mean_waiting_bytes"] - expl[ctl_t]["mean_waiting_bytes"]
        dd = decode_diff[a]
        arms_b[u] = {
            "concurrency_held": conc, "active_decoders_rel": dec, "busy_workers_rel": busy,
            "delay_realised": realised, "waiting_varied": varied, "waiting_rel": rel(a, "mean_waiting_bytes"),
            "clean": clean, "fresh_output_bytes": fresh[a],
            "qualifies": conc and realised and varied and clean,
            "added_waiting_bytes": dw,
            "decode_diff_ns": dd,
            # core-ns of decode per added MB waiting, with its interval
            "slope_ns_per_mb": tuple(x / (dw / 1e6) for x in dd) if dw > 0 else None,
        }
    qual = [u for u in DELAYED if arms_b[u]["qualifies"]]
    w0 = expl[ctl_t]["mean_waiting_bytes"]
    if not qual:
        test_b = "UNTESTED"
        why = "no delayed arm held concurrency, realised its delay, raised bytes waiting by 25% and stayed clean of fresh allocation: " + "; ".join(
            f"{u}: concurrency {arms_b[u]['concurrency_held']}, realised {arms_b[u]['delay_realised']}, "
            f"varied {arms_b[u]['waiting_varied']}, clean {arms_b[u]['clean']}" for u in DELAYED)
        removal, removal_why, local = "UNTESTED", "no qualifying arm", None
    else:
        raised = [u for u in qual if arms_b[u]["decode_diff_ns"][1] > 0]
        lowered = [u for u in qual if arms_b[u]["decode_diff_ns"][2] < 0]
        if raised:
            test_b = "WAITING-RAISES-DECODE"
            why = "with concurrency held, delaying delivery raised per-block decode cost in " + ", ".join(raised)
        elif lowered:
            test_b = "WAITING-LOWERS-DECODE"
            why = "with concurrency held, delaying delivery lowered per-block decode cost in " + ", ".join(lowered)
        else:
            test_b = "DECODE-UNMOVED"
            why = "with concurrency held, no delay moved per-block decode cost outside its 95% interval"
        # Linear projection from the most local qualifying arm (the smallest delay): what removing
        # the control's own waiting would buy, in core-ms, then in ms of wall at nine busy workers
        local = qual[0]
        b = arms_b[local]
        lo, hi = (x * w0 / b["added_waiting_bytes"] for x in b["decode_diff_ns"][1:])
        if lo >= ONE_MS_CORE_NS:
            removal = "REMOVAL-WORTH-1MS"
        elif hi < ONE_MS_CORE_NS:
            removal = "REMOVAL-UNDER-1MS"
        else:
            removal = "REMOVAL-UNRESOLVED"
        removal_why = (f"linear from {local}: removing the control's {w0 / 1e6:.2f} MB waiting projects "
                       f"[{lo / 1e6:+.1f}, {hi / 1e6:+.1f}] core-ms, [{lo / ONE_MS_CORE_NS:+.2f}, "
                       f"{hi / ONE_MS_CORE_NS:+.2f}] ms of wall at nine busy workers")
    traffic = [u for u in qual if verdict[u]["bytes"] == "MORE-TRAFFIC"]
    summary["verdict"] = verdict
    summary["test_b"] = {"outcome": test_b, "why": why, "arms": arms_b, "qualifying": qual,
                         "removal": removal, "removal_why": removal_why, "local_arm": local,
                         "more_traffic": traffic, "control_waiting_bytes": w0}
    summary["explanation"] = expl
    summary["overhead"] = over
    tag = "SMOKE " if smoke else ""
    m = lambda a: summary["arms"][a]["median_wall_s"] * 1e3
    gb = lambda a: summary["arms"][a]["median_decode_bytes"]
    parts = []
    for a, v in verdict.items():
        w = "production pool" if v["delay_ns"] is None else f"delay {v['delay_ns'] / 1e6:g} ms"
        b = (f", DRAM {gb(a) / 1e9:.3f} GB, {v['bytes_diff'][0] / 1e9:+.3f} [{v['bytes_diff'][1] / 1e9:+.3f}, {v['bytes_diff'][2] / 1e9:+.3f}]"
             if v["bytes_diff"] else "")
        parts.append(f"{w} {v['wall']}/{v['bytes']} {m(a):.2f} ms ({v['ms_moved']:+.2f} ms moved), "
                     f"{v['wall_ratio'][0]:.4f} [{v['wall_ratio'][1]:.4f}, {v['wall_ratio'][2]:.4f}], "
                     f"less its delay {v['wall_less_delay']}{b}")
    ex = "; ".join(
        f"{a}: active decoders {expl[a]['span_active_decoders']:.2f}, busy workers {expl[a]['span_busy_workers']:.2f} (working span), "
        f"waiting {expl[a]['mean_held_blocks']:.1f} blocks / {expl[a]['mean_waiting_bytes'] / 1e6:.1f} MB, "
        f"decode {expl[a]['decode_sum_ns'] / 1e6:.1f} core-ms"
        + (f" ({decode_diff[a][0] / 1e6:+.1f} [{decode_diff[a][1] / 1e6:+.1f}, {decode_diff[a][2] / 1e6:+.1f}])" if a in decode_diff else "")
        for a in TRACED)
    outcome = (
        f"{tag}VALID: against zero delay ({m(CONTROL):.2f} ms"
        + (f", DRAM {gb(CONTROL) / 1e9:.3f} GB" if bytes_ok else "")
        + "): " + "; ".join(parts)
        + f". TEST B: {test_b} ({why}). AT THE DEFAULT: {removal} ({removal_why})"
        + (f". More traffic: {', '.join(traffic)}" if traffic else "")
        + f". Traced, {prov['threads'] - 1} workers: {ex}"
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
