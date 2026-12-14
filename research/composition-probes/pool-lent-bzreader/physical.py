#!/usr/bin/env python3
"""Frozen physical i9 comparison: the public in-memory reader (BzReader::parallel_in_memory, the
whole-block pool's blocks lent at the measured cell) against the shipped reader
(decoder-composition--pool-lent-bzreader).

Registration: research/composition-probes/pool-lent-bzreader/README.md (frozen before data).
Recipe: `just bench-pool-lent-bzreader` (physical.sh). Derived from
../pool-osf-vs-shipped/physical.py at 652a222d: its process helpers, temperature,
memory-controller and clock panels are copied unchanged; the arms, the cell grid, the build
check and the decision rule are this registration's. Decides one question: whether the candidate
public reader delivers Wikidata at or above 6 GB/s and beats the shipped reader under the same
Read and BufRead contracts, within PERFORMANCE-POLICY §2 rule 2 (bench/primary_tradeoff.py).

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
import primary_tradeoff  # noqa: E402
from mtf_fold import paired_ratio_ci, t_crit_95  # noqa: E402

RECIPE = "bench-pool-lent-bzreader"
REGISTRATION = HERE / "README.md"
CHILD = "pool-lent-bzreader-real"
PIN_BUILD = "pin"
# arm: (binary, child arm, build). One pin binary, default features, carries every arm, so the
# stream decoder and the pool decode with the same kernels (OSF, default on the pin, in both).
ARM_SPEC = {
    "SH": ("real-pin", "R", PIN_BUILD),  # the shipped default: BzReader::parallel through Read, 256 KiB
    "SHL": ("real-pin", "L", PIN_BUILD),  # the shipped reader, each block lent (fill_buf)
    "IM": ("real-pin", "IR", PIN_BUILD),  # the candidate: parallel_in_memory through Read, 256 KiB
    "IML": ("real-pin", "IL", PIN_BUILD),  # the candidate, each block lent (fill_buf)
    "PL": ("real-pin", "PL", PIN_BUILD),  # the pool pushing blocks by reference (reported only)
}
ARMS = tuple(ARM_SPEC)
IN_MEMORY = ("IM", "IML")
COPY_OUT = ("SH", "IM")
CONTROL = "SHL"  # the temperature check's reference
REQUIRED_PIN_FEATURES = ("out-scratch-flat",)
FORBIDDEN_PIN_FEATURES = ("pooled-division",)  # the production build: no research feature
POOL_FROM = 10  # the in-memory reader runs the pool from ten threads asked (parallel::pool_workers)
POOL_WORKERS = 9  # parallel::POOL_WORKERS_FROM_TEN
# (corpus, threads); the first is primary. Wikidata where the dispatch runs (10, 20; x1 and x4),
# the 4-thread A/A control where it does not, and the text guards where it runs.
CELLS = (("x4", 10), ("x1", 10), ("x4", 20), ("x1", 20), ("x4", 4), ("text", 10), ("text", 20))
PRIMARY = ("x4", 10)
SMOKE_CELLS = (("smoke", 8), ("smoke", 4))
TEXT = "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"
TEXT_SHA256 = "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed"
SIX_GB_S = 6.0  # the owner's objective (decisions.md, 14 December 2026): GB/s of output
CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # the i9-10900K's nominal (reference-cycle) rate
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
# perf scales the memory controller's counts; a bare count is 64-byte lines (bench/imc.py)
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

ROUNDS = 12
SEED = 20261214
TIMEOUT_S = 180.0
SMOKE_ROUNDS = 2

DECODED_BYTES = {"x4": 838_800_784, "x1": 209_700_196, "text": 7_937_675}
TEMP_VOID_C = 5.0
MEASUREMENT_CAP_S = 3000.0
RSS_WEIGH = 1.10  # PERFORMANCE-POLICY §2 rule 4's weighing line, flagged on a PORT verdict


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


def pin_features(env: dict[str, str]) -> list[str]:
    """The root crate's features as resolved for the pin's child (`cargo tree`, locked)."""
    r = subprocess.run(
        ["cargo", "tree", "--locked", "-e", "features", "-i", "mibz2",
         "--manifest-path", str(HERE / "real" / "Cargo.toml")],
        capture_output=True, text=True, env=env, cwd=HERE / "real",
    )
    if r.returncode != 0:
        raise InvalidRun(f"cargo tree failed: {r.stderr.strip()[-400:]}")
    feats = sorted({line.split('feature "', 1)[1].split('"', 1)[0]
                    for line in r.stdout.splitlines() if line.lstrip("│├└─ ").startswith('mibz2 feature "')})
    return feats


def build(root: Path) -> tuple[dict[str, Path], dict[str, Any]]:
    """Build the child (`--locked --release`) on the pin's root crate, default features: the
    production build, OSF on and no research feature."""
    env = clean_env()
    feats = pin_features(env)
    missing = [f for f in REQUIRED_PIN_FEATURES if f not in feats]
    extra = [f for f in FORBIDDEN_PIN_FEATURES if f in feats]
    if missing or extra:
        raise InvalidRun(f"the pin's child lacks {missing} or has {extra} (resolved {feats})")
    manifest = HERE / "real" / "Cargo.toml"
    bins = {"real-pin": base._cargo_build_artifact(
        ["cargo", "build", "--manifest-path", str(manifest), "--locked", "--release"],
        target_name=CHILD,
        target_kind="bin",
        cwd=manifest.parent,
        env=env,
    )}
    info: dict[str, Any] = {n: {"path": str(p), "sha256": base.sha256_file(p)} for n, p in bins.items()}
    info["pin_features"] = feats
    return bins, info


def cell_key(cell: tuple[str, int]) -> str:
    return f"{cell[0]}/{cell[1]}T"


def schedule(rounds: int, cells: tuple[tuple[str, int], ...]) -> list[list[tuple[tuple[str, int], str]]]:
    """Each round visits every cell in a seeded order, every arm once per cell in a seeded order
    (complete paired rounds, cells interleaved so drift is shared)."""
    out = []
    for r in range(rounds):
        rng = random.Random(SEED + r)
        order = rng.sample(list(cells), len(cells))
        out.append([(c, a) for c in order for a in rng.sample(list(ARMS), len(ARMS))])
    return out


def child_cmd(bins: dict[str, Path], arm: str, corpus: Path, threads: int, sha: str) -> list[str]:
    binary, child_arm, build_name = ARM_SPEC[arm]
    return [str(bins[binary]), str(corpus), str(threads), child_arm, sha, build_name]


def materialize(tmp: Path, root: Path, smoke: bool) -> dict[str, Path]:
    """The corpora: Wikidata x4 (SHA-verified by the shared helper), Wikidata x1, its first
    quarter (x4 is four concatenated copies of the single file), and the text guard (SHA-verified);
    the smoke corpus otherwise."""
    if smoke:
        return {"smoke": base.materialize_smoke_corpus(tmp)}
    x4 = base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
    data = x4.read_bytes()
    q = len(data) // 4
    if len(data) % 4 or any(data[i * q:(i + 1) * q] != data[:q] for i in range(1, 4)):
        raise InvalidRun("wikidata x4 is not four copies of one file")
    x1 = tmp / "x1" / "wikidata.bz2"
    x1.parent.mkdir(exist_ok=True)
    x1.write_bytes(data[:q])
    text = root / TEXT
    if not text.exists() or base.sha256_file(text) != TEXT_SHA256:
        raise InvalidRun(f"{TEXT} is missing or not sha256 {TEXT_SHA256}")
    return {"x4": x4, "x1": x1, "text": text}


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
    bins, bin_info = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    imc = imc_preflight()
    print(f"memory-controller counters: {imc}", flush=True)
    with tempfile.TemporaryDirectory(prefix="mibz2-pool-lent-bzreader-") as tmp_s:
        tmp = Path(tmp_s)
        corpora = materialize(tmp, root, smoke)
        refs = {name: base.reference_decompress(p) for name, p in corpora.items()}
        for name, ref in refs.items():
            if not smoke and ref["out"] != DECODED_BYTES[name]:
                raise InvalidRun(f"{name} decodes to {ref['out']} bytes")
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
            "corpora_sha256": {n: base.sha256_file(p) for n, p in corpora.items()},
            "references": refs,
            "binaries": bin_info,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        order = schedule(rounds, cells)
        rows = []
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for r, visits in enumerate(order):
                if capped:
                    break
                for pos, (cell, arm) in enumerate(visits):
                    if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                        capped = True
                        print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                        break
                    corpus, threads = cell
                    cmd = child_cmd(bins, arm, corpora[corpus], threads, refs[corpus]["sha256"])
                    idle = imc_idle() if imc["ok"] else None
                    temp = package_temp_c()
                    with tempfile.TemporaryDirectory(prefix="pool-lent-perf-") as fd:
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
                    row = {"round": r, "position": pos, "cell": cell_key(cell), "corpus": corpus,
                           "threads": threads, "arm": arm, "temp_c_before": temp}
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
                        f"round {r} {cell_key(cell):>7} {arm:>4}: rc {res['rc']} "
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
    cells = [cell_key(tuple(c)) for c in prov["cells"]]
    expected = {(r, c, a) for r in range(rounds) for c in cells for a in ARMS}
    seen = {}
    for row in rows:
        key = (row["round"], row["cell"], row["arm"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} rows")
        return problems
    feats = prov["binaries"].get("pin_features", [])
    if not smoke and ([f for f in REQUIRED_PIN_FEATURES if f not in feats] or [f for f in FORBIDDEN_PIN_FEATURES if f in feats]):
        problems.append("the pin's child was not the production build (OSF on, no research feature)")
    plans: dict[tuple[str, str], set] = {}
    blocks: dict[str, set] = {}
    for (r, cell, a), row in sorted(seen.items()):
        c = row["child"]
        ref = prov["references"][row["corpus"]]
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"round {r} {cell} {a}: failed child")
            continue
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"]:
            problems.append(f"round {r} {cell} {a}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"round {r} {cell} {a}: invalid wall")
        build_name = ARM_SPEC[a][2]
        plans.setdefault((build_name, cell), set()).add(
            (c["threads"], c["window"], c["lazy"], c["service"], c["pipelined"])
        )
        blocks.setdefault(row["corpus"], set()).add(c["blocks"])
        workers = POOL_WORKERS if row["threads"] >= POOL_FROM else max(row["threads"] - 1, 1)
        dispatched = row["threads"] >= POOL_FROM and not smoke
        pooled = a == "PL" or (a in IN_MEMORY and dispatched)
        if a == "PL":
            want_path = f"pool({workers} workers + delivering thread)"
        elif pooled:
            want_path = "in-memory pool"
        else:
            want_path = "stream"
        if c.get("timed_path") != want_path:
            problems.append(f"round {r} {cell} {a}: timed path {c.get('timed_path')}, expected {want_path}")
        if pooled and c.get("candidates") != c.get("blocks"):
            problems.append(f"round {r} {cell} {a}: {c.get('candidates')} pool candidates for {c.get('blocks')} blocks")
        if not c.get("layout"):
            problems.append(f"round {r} {cell} {a}: no thread layout recorded")
        want = c["out"] if a in COPY_OUT else 0
        if c.get("copied_bytes") != want:
            problems.append(f"round {r} {cell} {a}: reader copied {c.get('copied_bytes')} B, expected {want}")
        if c.get("build") != build_name:
            problems.append(f"round {r} {cell} {a}: build {c.get('build')}, expected {build_name}")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
    for b, p in plans.items():
        if len(p) != 1:
            problems.append(f"decoder plan differs between {b} children: {sorted(p)}")
    for corpus, b in blocks.items():
        if len(b) != 1:
            problems.append(f"arms disagree on the block count of {corpus}: {sorted(b)}")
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


PAIRS = (("IM", "SH"), ("IML", "SHL"), ("IML", "PL"), ("SHL", "SH"), ("IML", "SH"))
WIKIDATA = ("x1", "x4")


def decide(cells: dict[str, dict[str, Any]], primary: str) -> tuple[str, list[str]]:
    """The frozen verdict (README, "Decision rule"): (route, policy lines)."""
    dispatched = [c for c in cells if int(c.split("/")[1][:-1]) >= POOL_FROM]
    wiki = [c for c in dispatched if c.split("/")[0] in WIKIDATA]
    status_lines = []
    routes = []
    for pair in ("IM/SH", "IML/SHL"):
        p = cells[primary]["ratios"][pair]
        if p[2] >= 1:
            routes.append(f"{pair} NO-ADVANCE")
            continue
        status, lines = primary_tradeoff.assess([
            {"corpus": "wikidata" if c.split("/")[0] in WIKIDATA else c.split("/")[0],
             "threads": int(c.split("/")[1][:-1]), "point": cells[c]["ratios"][pair][0],
             "lo": cells[c]["ratios"][pair][1], "hi": cells[c]["ratios"][pair][2]}
            for c in dispatched
        ])
        status_lines += [f"{pair}: {x}" for x in lines]
        slower = [c for c in wiki if cells[c]["ratios"][pair][1] > 1]
        routes.append(f"{pair} " + ("ADVANCE" if status in ("none", "delegated") and not slower
                                    else "OWNER-RESERVED"))
    return "; ".join(routes), status_lines


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule over every row."""
    problems = validate(rows, prov, smoke=smoke)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    rounds = prov["rounds"]
    cell_list = [cell_key(tuple(c)) for c in prov["cells"]]
    by: dict[tuple[str, str], list] = {(c, a): [None] * rounds for c in cell_list for a in ARMS}
    for row in rows:
        by[(row["cell"], row["arm"])][row["round"]] = row
    summary: dict[str, Any] = {"imc": prov.get("imc"), "cells": {}}
    void = []
    for cell in cell_list:
        wall = {a: [by[(cell, a)][r]["child"]["wall"] for r in range(rounds)] for a in ARMS}
        temps = {a: [by[(cell, a)][r]["temp_c_before"] for r in range(rounds)] for a in ARMS}
        dbytes = {a: [decode_bytes(by[(cell, a)][r]) for r in range(rounds)] for a in ARMS}
        bytes_ok = all(v is not None for a in ARMS for v in dbytes[a])
        out_bytes = by[(cell, CONTROL)][0]["child"]["out"]
        s: dict[str, Any] = {"arms": {}}
        for a in ARMS:
            known = [t for t in temps[a] if t is not None]
            med = statistics.median(wall[a])
            s["arms"][a] = {
                "median_wall_s": med,
                "gb_per_s": out_bytes / med / 1e9,
                "min_wall_s": min(wall[a]),
                "max_wall_s": max(wall[a]),
                "median_clock_ghz": median_or_none([clock_ghz(by[(cell, a)][r]) for r in range(rounds)]),
                "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok else None,
                "median_temp_c_before": statistics.median(known) if known else None,
                "median_cpu_s": statistics.median(
                    by[(cell, a)][r]["user_s"] + by[(cell, a)][r]["sys_s"] for r in range(rounds)
                ),
                "median_maxrss_kib": statistics.median(by[(cell, a)][r]["maxrss_kib"] for r in range(rounds)),
            }
        t_ctl = s["arms"][CONTROL]["median_temp_c_before"]
        void += [
            f"{cell} {a} median package temperature differs from {CONTROL} by more than 5 C"
            for a in ARMS
            if s["arms"][a]["median_temp_c_before"] is not None
            and t_ctl is not None
            and abs(s["arms"][a]["median_temp_c_before"] - t_ctl) > TEMP_VOID_C
        ]
        s["ratios"] = {f"{a}/{b}": paired_ratio_ci(wall[a], wall[b]) for a, b in PAIRS}
        s["differences_ms"] = {
            f"{a}-{b}": tuple(x * 1e3 for x in paired_diff_ci(wall[a], wall[b])) for a, b in PAIRS
        }
        s["dram_differences_gb"] = (
            {f"{a}-{b}": tuple(x / 1e9 for x in paired_diff_ci(dbytes[a], dbytes[b])) for a, b in PAIRS}
            if bytes_ok
            else None
        )
        for a, b in (("IM", "SH"), ("IML", "SHL")):
            s[f"rss_ratio_{a}_{b}"] = s["arms"][a]["median_maxrss_kib"] / s["arms"][b]["median_maxrss_kib"]
            s[f"cpu_ratio_{a}_{b}"] = s["arms"][a]["median_cpu_s"] / s["arms"][b]["median_cpu_s"]
            s[f"verdict_{a}_{b}"] = cls(s["ratios"][f"{a}/{b}"], "FASTER", "SLOWER", "UNRESOLVED")
        summary["cells"][cell] = s
    if void:
        return {"outcome": "VOID: " + "; ".join(void[:8]), "problems": void, "summary": summary}
    tag = "SMOKE " if smoke else ""
    primary = cell_list[0]
    route, lines = decide(summary["cells"], primary)
    flags = []
    if any(summary["cells"][c][f"rss_ratio_{a}_{b}"] > RSS_WEIGH
           for c in cell_list for a, b in (("IM", "SH"), ("IML", "SHL"))):
        flags.append("RSS-WEIGH")
    control = [c for c in cell_list if int(c.split("/")[1][:-1]) < POOL_FROM]
    if any(summary["cells"][c]["verdict_IM_SH"] != "UNRESOLVED" or summary["cells"][c]["verdict_IML_SHL"] != "UNRESOLVED"
           for c in control):
        flags.append("CONTROL-DIFFERS")
    six = {c: {a: summary["cells"][c]["arms"][a]["gb_per_s"] for a in ("IM", "IML", "SH", "SHL")}
           for c in cell_list if c.split("/")[0] in WIKIDATA}
    crosses = sorted(f"{c} {a}" for c, v in six.items() for a in ("IM", "IML") if v[a] >= SIX_GB_S)
    summary["route"] = route
    summary["policy"] = lines
    summary["flags"] = flags
    summary["six_gb_s"] = {"objective": SIX_GB_S, "cells": six, "crossed": crosses}
    r = lambda c, k: "{:.4f} [{:.4f}, {:.4f}]".format(*summary["cells"][c]["ratios"][k])
    g = lambda c, a: summary["cells"][c]["arms"][a]["gb_per_s"]
    parts = [
        f"{c} IM/SH {r(c, 'IM/SH')} ({g(c, 'IM'):.2f} against {g(c, 'SH'):.2f} GB/s), "
        f"IML/SHL {r(c, 'IML/SHL')} ({g(c, 'IML'):.2f} against {g(c, 'SHL'):.2f} GB/s), "
        f"IML/PL {r(c, 'IML/PL')}, RSS {summary['cells'][c]['rss_ratio_IML_SHL']:.3f}, "
        f"CPU {summary['cells'][c]['cpu_ratio_IML_SHL']:.3f}"
        for c in cell_list
    ]
    six_line = f"6 GB/s crossed: {', '.join(crosses) if crosses else 'none'}"
    outcome = f"{tag}VALID: {route}{' +' + '+'.join(flags) if flags else ''}; {six_line}; " + "; ".join(parts)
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
