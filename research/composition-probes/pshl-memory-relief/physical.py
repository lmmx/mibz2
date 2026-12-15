#!/usr/bin/env python3
"""Frozen physical i9 PSHL memory-relief comparison (decoder-composition--pshl-memory-relief).

Registration: research/composition-probes/pshl-memory-relief/README.md (frozen before data).
Recipe: `just bench-pshl-memory-relief` (physical.sh). Child, perf and IMC helpers from
../fully-paid-pool-x4/physical.py (research/fully-paid-pool-x4 76bdc7b5), unchanged where
copied. Comparative development: no production change, adoption or release gate.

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

RECIPE = "bench-pshl-memory-relief"
REGISTRATION = HERE / "README.md"
BUILD = "pin"
# arm: child arm (one executable, built at the pin)
ARM_SPEC = {
    "SHL": "L",  # the stream decoder, lent (context)
    "PSHL": "PL",  # the stock whole-block pool: finder first, window 4W (the comparator)
    "PL4": "PL4",  # the levers module, both levers off (its own factorial origin)
    "PW2": "PW2",  # finder first, window 2W
    "PI4": "PI4",  # incremental discovery, window 4W
    "PI2": "PI2",  # incremental discovery, window 2W (the joint candidate)
}
ARMS = tuple(ARM_SPEC)
POOLED = ("PSHL", "PL4", "PW2", "PI4", "PI2")
WINDOW_MULT = {"PSHL": 4, "PL4": 4, "PW2": 2, "PI4": 4, "PI2": 2}
CANDIDATE, COMPARATOR, ORIGIN = "PI2", "PSHL", "PL4"

CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # the i9-10900K's nominal (reference-cycle) rate
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
# perf scales the memory controller's counts; a bare count is 64-byte lines (bench/imc.py)
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

# cells: (corpus, requested threads), registered order; x4 is primary at 10 threads
PRIMARY = ("x4", 10)
SCALING = ("x4", 6)
GUARDS = {
    "text": ("research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
             "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed"),
    "records": ("research/pooled-division/corpora/records.bz2",
                "616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b"),
    "random": ("research/pooled-division/corpora/random.bz2",
               "69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198"),
}
CELLS = (PRIMARY, SCALING, ("text", 10), ("records", 10), ("random", 10))
SMOKE_CELLS = (("smoke", 8), ("smoke", 4))
ROUNDS = 12
SEED = 20261213
TIMEOUT_S = 180.0
SMOKE_ROUNDS = 2

DECODED_BYTES = 838_800_784
TEMP_VOID_C = 5.0
MEASUREMENT_CAP_S = 2700.0
# frozen decision constants (README, Frozen decision rule)
NONINFERIOR = 1.01  # wall ratio upper bound a relief may carry
GUARD_MAX = 1.03  # guard median paired wall ratio, candidate against comparator
EQUIV = (0.99, 1.01)  # PL4/PSHL interval inside this: the levers module reproduces the pool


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




def clean_env() -> dict[str, str]:
    return {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }


def build(root: Path) -> tuple[Path, dict[str, Any]]:
    """Build the one child (`--locked --release`) on the pin's root crate."""
    manifest = HERE / "real" / "Cargo.toml"
    exe = base._cargo_build_artifact(
        ["cargo", "build", "--manifest-path", str(manifest), "--locked", "--release"],
        target_name="pshl-memory-relief-real",
        target_kind="bin",
        cwd=manifest.parent,
        env=clean_env(),
    )
    return exe, {"path": str(exe), "sha256": base.sha256_file(exe)}


def workers_of(threads: int) -> int:
    return max(threads - 1, 1)


def schedule(rounds: int, cells: tuple) -> list[tuple[int, str, int, list[str]]]:
    """Every arm once per (round, cell), in a seeded random order: complete paired rounds."""
    out = []
    for r in range(rounds):
        for ci, (corpus, threads) in enumerate(cells):
            order = random.Random(SEED + 1000 * r + ci).sample(list(ARMS), len(ARMS))
            out.append((r, corpus, threads, order))
    return out


def materialize(tmp: Path, root: Path, smoke: bool) -> dict[str, tuple[Path, dict[str, Any]]]:
    """Every corpus of the grid with its libbzip2 reference (exact size and SHA-256)."""
    got: dict[str, tuple[Path, dict[str, Any]]] = {}
    if smoke:
        p = base.materialize_smoke_corpus(tmp)
        got["smoke"] = (p, base.reference_decompress(p))
        return got
    x4 = base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
    ref = base.reference_decompress(x4)
    if ref["out"] != DECODED_BYTES:
        raise InvalidRun(f"wikidata x4 decodes to {ref['out']} bytes")
    got["x4"] = (x4, ref)
    for name, (rel, sha) in GUARDS.items():
        p = root / rel
        if not p.is_file() or base.sha256_file(p) != sha:
            raise InvalidRun(f"guard corpus {rel} missing or not {sha}")
        got[name] = (p, base.reference_decompress(p))
    return got


def run(out: Path, *, smoke: bool, root: Path = base.ROOT) -> int:
    """Run the frozen attempt into `out` and score it."""
    out.mkdir(parents=True, exist_ok=True)
    cells = SMOKE_CELLS if smoke else CELLS
    rounds = SMOKE_ROUNDS if smoke else ROUNDS
    if not smoke:
        base.check_baseline_env()
    git = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    (out / "commits.txt").write_text(
        f"head {git['head']}\nperformance_fingerprint {git['performance_fingerprint']}\n"
    )
    host = base.check_host(out, require_i9=not smoke, require_perf=False)
    exe, bin_info = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    imc = imc_preflight()
    print(f"memory-controller counters: {imc}", flush=True)
    with tempfile.TemporaryDirectory(prefix="mibz2-pshl-memory-relief-") as tmp_s:
        corpora = materialize(Path(tmp_s), root, smoke)
        provenance = {
            "recipe": RECIPE,
            "smoke": smoke,
            "git": after,
            "registration_sha256": base.sha256_file(REGISTRATION),
            "physical_py_sha256": base.sha256_file(Path(__file__)),
            "cells": [list(c) for c in cells],
            "rounds": rounds,
            "seed": SEED,
            "arms": list(ARMS),
            "arm_spec": ARM_SPEC,
            "imc": imc,
            "corpora": {k: {"sha256": base.sha256_file(p), "reference": ref} for k, (p, ref) in corpora.items()},
            "binary": bin_info,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        rows = []
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for r, corpus, threads, arms in schedule(rounds, cells):
                if capped:
                    break
                path, ref = corpora[corpus]
                for pos, arm in enumerate(arms):
                    if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                        capped = True
                        print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                        break
                    cmd = [str(exe), str(path), str(threads), ARM_SPEC[arm], ref["sha256"], BUILD]
                    idle = imc_idle() if imc["ok"] else None
                    temp = package_temp_c()
                    with tempfile.TemporaryDirectory(prefix="pshl-relief-perf-") as fd:
                        perf_csv = Path(fd) / "imc.csv"
                        if imc["ok"]:
                            ctl, ack = Path(fd) / "ctl", Path(fd) / "ack"
                            os.mkfifo(ctl)
                            os.mkfifo(ack)
                            cmd = [
                                "perf", "stat", "-a", "-D", "-1",
                                f"--control=fifo:{ctl},{ack}",
                                "-x,", "-o", str(perf_csv),
                                "-e", ",".join(IMC_EVENTS + CLOCK_EVENTS),
                                "--", *cmd,
                                "--perf-ctl-fifo", str(ctl), "--perf-ack-fifo", str(ack),
                            ]
                        res = child(cmd, TIMEOUT_S)
                        perf_text = perf_csv.read_text() if imc["ok"] and perf_csv.exists() else ""
                        imc_row = parse_imc(perf_text) if perf_text else None
                        clock_row = parse_clock(perf_text) if perf_text else None
                    row = {"round": r, "corpus": corpus, "threads": threads, "position": pos,
                           "arm": arm, "temp_c_before": temp}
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
                        f"round {r} {corpus}@{threads} {arm:>5}: rc {res['rc']} "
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
    cells = [tuple(c) for c in prov["cells"]]
    expected = {(r, c, t, a) for r in range(rounds) for (c, t) in cells for a in ARMS}
    seen = {}
    for row in rows:
        key = (row["round"], row["corpus"], row["threads"], row["arm"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} rows")
        return problems
    plans: dict[tuple, set] = {}
    blocks: dict[str, set] = {}
    for (r, corpus, threads, a), row in sorted(seen.items()):
        c = row["child"]
        tag = f"round {r} {corpus}@{threads} {a}"
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"{tag}: failed child")
            continue
        ref = prov["corpora"][corpus]["reference"]
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"]:
            problems.append(f"{tag}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"{tag}: invalid wall")
        if c.get("build") != BUILD:
            problems.append(f"{tag}: build {c.get('build')}, expected {BUILD}")
        plans.setdefault((corpus, threads), set()).add(
            (c["threads"], c["window"], c["lazy"], c["service"], c["pipelined"])
        )
        blocks.setdefault(corpus, set()).add(c["blocks"])
        w = workers_of(threads)
        want_path = f"pool({w} workers + delivering thread)" if a in POOLED else "stream"
        if c.get("timed_path") != want_path:
            problems.append(f"{tag}: timed path {c.get('timed_path')}, expected {want_path}")
        if a in POOLED:
            if c.get("fallback") is not False:
                problems.append(f"{tag}: the pool fell back to the stream decoder")
            if c.get("pool_window") != WINDOW_MULT[a] * w:
                problems.append(f"{tag}: window {c.get('pool_window')}, expected {WINDOW_MULT[a] * w}")
        if c.get("hwm_reset") is not True or not c.get("timed_hwm_kib"):
            problems.append(f"{tag}: the timed decode's peak RSS was not isolated")
        if c.get("copied_bytes") != 0:
            problems.append(f"{tag}: reader copied {c.get('copied_bytes')} B, expected 0")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
    for k, p in plans.items():
        if len(p) != 1:
            problems.append(f"decoder plan differs within {k}: {sorted(p)}")
    for k, b in blocks.items():
        if len(b) != 1:
            problems.append(f"arms disagree on the block count of {k}: {sorted(b)}")
    return problems


def cls(ci: tuple[float, float, float], below: str, above: str, neither: str) -> str:
    return below if ci[2] < 1 else (above if ci[1] > 1 else neither)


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


def cell_summary(by: dict[str, list[dict[str, Any]]], rounds: int) -> dict[str, Any]:
    """Per-arm medians, paired ratios and differences for one (corpus, threads) cell."""
    wall = {a: [by[a][r]["child"]["wall"] for r in range(rounds)] for a in ARMS}
    cpu = {a: [by[a][r]["user_s"] + by[a][r]["sys_s"] for r in range(rounds)] for a in ARMS}
    # the timed decode's own peak (VmHWM reset just before it), not the whole child's rusage,
    # which also spans the untimed stream-decoder record pass
    rss = {a: [float(by[a][r]["child"]["timed_hwm_kib"]) for r in range(rounds)] for a in ARMS}
    dbytes = {a: [decode_bytes(by[a][r]) for r in range(rounds)] for a in ARMS}
    bytes_ok = all(v is not None for a in ARMS for v in dbytes[a])
    temps = {a: [t for t in (by[a][r]["temp_c_before"] for r in range(rounds)) if t is not None] for a in ARMS}
    s: dict[str, Any] = {"arms": {}}
    for a in ARMS:
        s["arms"][a] = {
            "median_wall_s": statistics.median(wall[a]),
            "min_wall_s": min(wall[a]),
            "max_wall_s": max(wall[a]),
            "median_cpu_s": statistics.median(cpu[a]),
            "median_timed_peak_rss_kib": statistics.median(rss[a]),
            "median_child_maxrss_kib": statistics.median(by[a][r]["maxrss_kib"] for r in range(rounds)),
            "median_rss_before_kib": statistics.median(by[a][r]["child"]["hwm_before_kib"] for r in range(rounds)),
            "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok else None,
            "median_clock_ghz": median_or_none([clock_ghz(by[a][r]) for r in range(rounds)]),
            "median_temp_c_before": statistics.median(temps[a]) if temps[a] else None,
            "median_ahead_scans": statistics.median(by[a][r]["child"].get("ahead_scans", 0) for r in range(rounds)),
        }
    pairs = [(a, COMPARATOR) for a in ARMS if a != COMPARATOR] + [
        (a, ORIGIN) for a in ("PW2", "PI4", "PI2")
    ]
    s["wall_ratio"] = {f"{a}/{b}": paired_ratio_ci(wall[a], wall[b]) for a, b in pairs}
    s["cpu_ratio"] = {f"{a}/{b}": paired_ratio_ci(cpu[a], cpu[b]) for a, b in pairs}
    s["rss_ratio"] = {f"{a}/{b}": paired_ratio_ci(rss[a], rss[b]) for a, b in pairs}
    s["wall_diff_ms"] = {f"{a}-{b}": tuple(x * 1e3 for x in paired_diff_ci(wall[a], wall[b])) for a, b in pairs}
    s["dram_diff_gb"] = (
        {f"{a}-{b}": tuple(x / 1e9 for x in paired_diff_ci(dbytes[a], dbytes[b])) for a, b in pairs}
        if bytes_ok
        else None
    )
    # the factorial interaction on wall (reported, never a verdict, never a sum)
    r = lambda k: s["wall_ratio"][k][0]
    s["wall_interaction"] = r("PI2/PL4") / (r("PW2/PL4") * r("PI4/PL4"))
    return s


def verdict(s: dict[str, Any]) -> str:
    """The frozen primary rule: the candidate against the comparator in one cell."""
    w = s["wall_ratio"][f"{CANDIDATE}/{COMPARATOR}"]
    rss = s["rss_ratio"][f"{CANDIDATE}/{COMPARATOR}"]
    d = (s["dram_diff_gb"] or {}).get(f"{CANDIDATE}-{COMPARATOR}")
    # (memory-controller counters unavailable: peak RSS alone; the outcome says DRAM n/a)
    less_dram = d is not None and d[2] < 0
    less_rss = rss[2] < 1
    if w[2] < 1 and (less_dram or less_rss):
        return "RELIEF-FASTER"
    if w[2] <= NONINFERIOR and (less_dram or less_rss):
        return "RELIEF"
    if w[1] > 1:
        return "SLOWER"
    if less_dram or less_rss:
        return "TRADE"
    return "NO-RELIEF"


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule over every row."""
    problems = validate(rows, prov, smoke=smoke)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    rounds = prov["rounds"]
    cells = [tuple(c) for c in prov["cells"]]
    summary: dict[str, Any] = {"imc": prov.get("imc"), "cells": {}}
    void = []
    for corpus, threads in cells:
        by = {a: [None] * rounds for a in ARMS}
        for row in rows:
            if row["corpus"] == corpus and row["threads"] == threads:
                by[row["arm"]][row["round"]] = row
        s = cell_summary(by, rounds)
        summary["cells"][f"{corpus}@{threads}"] = s
        t_ctl = s["arms"][COMPARATOR]["median_temp_c_before"]
        for a in ARMS:
            t = s["arms"][a]["median_temp_c_before"]
            if t is not None and t_ctl is not None and abs(t - t_ctl) > TEMP_VOID_C:
                void.append(f"{corpus}@{threads} {a} median package temperature differs from {COMPARATOR} by more than 5 C")
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}
    tag = "SMOKE " if smoke else ""
    prim = f"{cells[0][0]}@{cells[0][1]}"
    sec = f"{cells[1][0]}@{cells[1][1]}"
    P, S = summary["cells"][prim], summary["cells"][sec]
    primary, scaling = verdict(P), verdict(S)
    equiv = P["wall_ratio"][f"{ORIGIN}/{COMPARATOR}"]
    origin = "REPRODUCES" if EQUIV[0] <= equiv[1] and equiv[2] <= EQUIV[1] else "DIFFERS"
    guards = {}
    for k, s in summary["cells"].items():
        if k in (prim, sec):
            continue
        g = s["wall_ratio"][f"{CANDIDATE}/{COMPARATOR}"][0]
        guards[k] = "PASS" if g <= GUARD_MAX else "FAIL"
    gstate = "GUARDS-PASS" if all(v == "PASS" for v in guards.values()) else "GUARDS-FAIL"
    summary["verdict"] = {"primary": primary, "scaling": scaling, "origin": origin, "guards": guards}
    fr = lambda s, k: f"{s['wall_ratio'][k][0]:.4f} [{s['wall_ratio'][k][1]:.4f}, {s['wall_ratio'][k][2]:.4f}]"
    fd = lambda s, k: ("n/a" if not s["dram_diff_gb"] else f"{s['dram_diff_gb'][k][0]:+.3f} [{s['dram_diff_gb'][k][1]:+.3f}, {s['dram_diff_gb'][k][2]:+.3f}] GB")
    fm = lambda s, a: s["arms"][a]["median_wall_s"] * 1e3
    frss = lambda s, a: s["arms"][a]["median_timed_peak_rss_kib"] / 1024
    k = f"{CANDIDATE}/{COMPARATOR}"
    kd = f"{CANDIDATE}-{COMPARATOR}"
    outcome = (
        f"{tag}VALID: {prim} {primary}; {sec} {scaling}; origin {origin}; {gstate}; "
        f"{prim}: PI2/PSHL wall {fr(P, k)} ({fm(P, 'PI2'):.2f} against {fm(P, 'PSHL'):.2f} ms), "
        f"DRAM {fd(P, kd)}, peak RSS {frss(P, 'PI2'):.1f} against {frss(P, 'PSHL'):.1f} MiB; "
        f"factorial on PL4: PW2 {fr(P, 'PW2/PL4')}, PI4 {fr(P, 'PI4/PL4')}, PI2 {fr(P, 'PI2/PL4')}; "
        f"PL4/PSHL {fr(P, 'PL4/PSHL')}; SHL {fm(P, 'SHL'):.2f} ms; "
        f"{sec}: PI2/PSHL wall {fr(S, k)}, DRAM {fd(S, kd)}; "
        "guards " + ", ".join(f"{g} {summary['cells'][g]['wall_ratio'][k][0]:.4f}" for g in guards)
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
