#!/usr/bin/env python3
"""Frozen physical i9 scanner and worker timeline in the faithful lending cell (decoder-composition--oracle-crossing-composition).

Registration: research/composition-probes/oracle-crossing-composition/timeline/README.md (frozen
before data). Recipe: `just bench-oracle-crossing-timeline` (physical.sh). The real-scanning scorer
(../realscan/physical.py at c5ebbad4) with these arms and the decision rule in the registration.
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
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "bench"))

import ideal_screen as base  # noqa: E402
from mtf_fold import paired_ratio_ci, t_crit_95  # noqa: E402

RECIPE = "bench-oracle-crossing-timeline"
REGISTRATION = HERE / "README.md"
CONTROL = "SCa0nL"
ORACLE_ARMS = ("SCa0nL", "SCa0nLt", "Ca0nL", "Ca0nLt")
ARMS = ORACLE_ARMS
WALKS = {a: "codes" for a in ARMS}
SKIP_COPY = ARMS
LEND = ARMS
NO_PER_PASS = ARMS
CANDIDATES = ARMS
TRACED = ("SCa0nLt", "Ca0nLt")
TWIN = {"SCa0nLt": "SCa0nL", "Ca0nLt": "Ca0nL"}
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
SEED = 20261214
TIMEOUT_S = 180.0
SMOKE_THREADS = 8
SMOKE_ROUNDS = 3

DECODED_BYTES = 838_800_784
THRESHOLD_S = 0.08388  # 10 GB/s for 838,800,784 decoded bytes
RECEIPT_SC_S = 0.10871  # frontier/model/receipt.json, ideal S and C together
TEMP_VOID_C = 5.0
CROSS_ROUND_SHARE = 2 / 3
MEASUREMENT_CAP_S = 1800.0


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
        target_name="oracle-crossing-timeline",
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
    """The frozen decomposition of one traced timed decode (README, decision rule)."""
    wall = int(child["wall"] * 1e9)
    tl = {t["name"]: t["marks"] for t in child["timeline"]}
    scan = states(tl["mibz2-scan"], SCANNER, "other", wall)
    workers = {n: states(m, WORKER, "other", wall) for n, m in tl.items() if n.startswith("mibz2-") and n != "mibz2-scan"}
    reader = states(tl.get("main", []), READER, "busy", wall)
    tot = lambda iv, st: sum(b - a for s_, a, b in iv if s_ == st)
    issued = {m[2]: m[0] for m in tl["mibz2-scan"] if m[1] == "Issued"}
    got, ready = {}, {}
    cpu = 0
    rq = 0
    for n, m in tl.items():
        if n.startswith("mibz2-") and n != "mibz2-scan":
            open_ = None
            for ns, kind, place, c, w in m:
                if kind == "JobGot":
                    got[place] = ns
                elif kind == "Ready":
                    ready[place] = ns
                elif kind == "DecodeStart":
                    open_ = (c, w)
                elif kind == "DecodeEnd" and open_ and c >= 0 and open_[0] >= 0:
                    cpu += c - open_[0]
                    if w >= 0 and open_[1] >= 0:
                        rq += w - open_[1]
                    open_ = None
    taken = {m[2]: m[0] for m in tl.get("main", []) if m[1] == "Taken"}
    last_issued = max(issued.values()) if issued else 0
    # worker waits before the scanner's last block, attributed to what the scanner was doing
    before = [(s_, a, min(b, last_issued)) for w in workers.values() for s_, a, b in w if s_ == "wait" and a < last_issued]
    att = overlap(before, scan)
    starve = sum(b - a for _, a, b in before)
    lag = lambda x, y: statistics.median(y[p] - x[p] for p in x if p in y) if x and y else None
    scan_busy = tot(scan, "scan") + tot(scan, "send")
    work = sum(tot(w, "work") for w in workers.values())
    reader_busy = tot(reader, "busy")
    return {
        "wall_ns": wall,
        "workers": len(workers),
        "blocks_issued": len(issued),
        "blocks_got": len(got),
        "blocks_ready": len(ready),
        "blocks_taken": len(taken),
        "scanner_ns": {st: tot(scan, st) for st in ("scan", "send", "slot", "input", "other")},
        "scanner_busy_share": scan_busy / wall,
        "worker_work_ns": work,
        "worker_wait_ns": sum(tot(w, "wait") for w in workers.values()),
        "worker_decode_cpu_ns": cpu,
        "worker_runqueue_ns": rq,
        "reader_busy_ns": reader_busy,
        "reader_wait_ns": tot(reader, "wait"),
        "starve_ns": starve,
        "starve_by_scanner_state": att,
        "starve_while_scanning_ns": att.get("scan", 0) + att.get("send", 0),
        "starve_other_ns": starve - att.get("scan", 0) - att.get("send", 0),
        "first_issued_ns": min(issued.values()) if issued else None,
        "last_issued_ns": last_issued,
        "last_ready_ns": max(ready.values()) if ready else None,
        "tail_after_last_issued_ns": wall - last_issued,
        "median_issue_to_got_ns": lag(issued, got),
        "median_got_to_ready_ns": lag(got, ready),
        "median_ready_to_taken_ns": lag(ready, taken),
        "busy_core_ns": scan_busy + work + reader_busy,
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
    return {"seconds": dt, "rate_bps": sum(e["bytes"] for e in parsed.values()) / dt}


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
    with tempfile.TemporaryDirectory(prefix="mibz2-oracle-crossing-timeline-") as tmp_s:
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
        if c.get("traced") is not (a in TRACED):
            problems.append(f"round {r} {a}: traced {c.get('traced')}, wrong for the arm")
        elif a in TRACED:
            try:
                t = timeline_summary(c)
                n = c["blocks"]
                if not (t["blocks_issued"] == t["blocks_got"] == t["blocks_ready"] == n):
                    problems.append(f"round {r} {a}: timeline incomplete {t['blocks_issued']}/{t['blocks_got']}/{t['blocks_ready']} of {n} blocks")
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
            "ratio_vs_SCa0nL": paired_ratio_ci(wall[a], wall[CONTROL]),
            "median_clock_ghz": median_or_none([clock_ghz(by[a][r]) for r in range(rounds)]),
            "median_replay_walk_ns": statistics.median(c["replay_walk_ns"] for c in ct),
            "median_replay_edge_copy_ns": statistics.median(c["replay_edge_copy_ns"] for c in ct),
            "replay_edge_copy_bytes": ct[0]["replay_edge_copy_bytes"],
            "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok else None,
            "median_temp_c_before": statistics.median(known) if known else None,
        }
    t_ctl = summary["arms"][CONTROL]["median_temp_c_before"]
    void = [
        f"{a} median package temperature differs from SCa0nL by more than 5 C"
        for a in ARMS
        if summary["arms"][a]["median_temp_c_before"] is not None
        and t_ctl is not None
        and abs(summary["arms"][a]["median_temp_c_before"] - t_ctl) > TEMP_VOID_C
    ]
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}

    # The timeline's own cost: each traced arm against its untraced twin
    overhead = {}
    for t_arm, u_arm in TWIN.items():
        ratio = paired_ratio_ci(wall[t_arm], wall[u_arm])
        overhead[t_arm] = {"wall_ratio": ratio, "flag": ratio[2] > OVERHEAD_FLAG}
    perturbed = any(v["flag"] for v in overhead.values())
    # The decomposition, per traced arm, as medians over rounds
    tls = {a: [timeline_summary(by[a][r]["child"]) for r in range(rounds)] for a in TRACED}
    med = lambda a, k: statistics.median(x[k] for x in tls[a])
    decomp = {}
    for a in TRACED:
        d = {k: med(a, k) for k in (
            "scanner_busy_share", "worker_work_ns", "worker_wait_ns", "worker_decode_cpu_ns",
            "worker_runqueue_ns", "reader_busy_ns", "reader_wait_ns", "starve_ns",
            "starve_while_scanning_ns", "starve_other_ns", "first_issued_ns", "last_issued_ns",
            "tail_after_last_issued_ns", "median_issue_to_got_ns", "median_got_to_ready_ns",
            "median_ready_to_taken_ns", "busy_core_ns", "wall_ns")}
        d["scanner_ns"] = {st: statistics.median(x["scanner_ns"][st] for x in tls[a]) for st in ("scan", "send", "slot", "input", "other")}
        states_ = sorted({k for x in tls[a] for k in x["starve_by_scanner_state"]})
        d["starve_by_scanner_state"] = {st: statistics.median(x["starve_by_scanner_state"].get(st, 0) for x in tls[a]) for st in states_}
        d["workers"] = tls[a][0]["workers"]
        decomp[a] = d
    r_ = decomp["Ca0nLt"]
    starve = r_["starve_ns"]
    other = r_["starve_other_ns"]
    if r_["scanner_busy_share"] >= SCAN_BUSY_WORK and other <= STARVE_OTHER_WORK * starve:
        cls = "SCANNER-WORK"
    elif other >= STARVE_OTHER_DELIVERY * starve and other >= STARVE_DELIVERY_FLOOR * r_["workers"] * r_["wall_ns"]:
        waits = {k: v for k, v in r_["starve_by_scanner_state"].items() if k not in ("scan", "send")}
        cls = "DELIVERY (workers starved while the scanner waited on " + (max(waits, key=waits.get) if waits else "unknown") + ")"
    else:
        cls = "MIXED"
    screen_ms = r_["busy_core_ns"] / CORES / 1e6
    screen = "FITS-OPTIMISTICALLY" if screen_ms <= THRESHOLD_S * 1e3 else "DOES-NOT-FIT"
    summary["overhead"] = overhead
    summary["decomposition"] = decomp
    summary["class"] = cls
    summary["pool_screen"] = {"busy_core_ms": r_["busy_core_ns"] / 1e6, "per_core_ms": screen_ms, "verdict": screen}
    ghz = {a: summary["arms"][a]["median_clock_ghz"] for a in ARMS}
    tag = "SMOKE " if smoke else ""
    outcome = (
        f"{tag}VALID: {cls}; scanner busy {r_['scanner_busy_share']:.3f} of wall, "
        f"slot wait {r_['scanner_ns']['slot'] / 1e6:.2f} ms, input wait {r_['scanner_ns']['input'] / 1e6:.2f} ms; "
        f"worker starvation {starve / 1e6:.1f} ms summed, {other / 1e6:.1f} ms of it while the scanner was not scanning; "
        f"pool screen {screen} ({screen_ms:.2f} ms per core over {CORES}, optimistic); "
        f"timeline overhead Ca0nLt/Ca0nL {overhead['Ca0nLt']['wall_ratio'][0]:.4f} "
        f"[{overhead['Ca0nLt']['wall_ratio'][1]:.4f}, {overhead['Ca0nLt']['wall_ratio'][2]:.4f}]"
        f"{' PERTURBED' if perturbed else ''}; "
        + ", ".join(f"{a} {summary['arms'][a]['median_wall_s'] * 1e3:.2f} ms" for a in ARMS)
        + "; clocks " + ", ".join(f"{a} {'n/a' if g is None else f'{g:.2f} GHz'}" for a, g in ghz.items())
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
