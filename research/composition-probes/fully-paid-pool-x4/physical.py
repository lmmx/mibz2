#!/usr/bin/env python3
"""Frozen physical i9 fully paid pool comparison on Wikidata x4 (decoder-composition--fully-paid-pool-x4).

Registration: research/composition-probes/fully-paid-pool-x4/README.md (frozen before data).
Recipe: `just bench-fully-paid-pool-x4` (physical.sh). Helpers copied unchanged from the pool8
scorer (../oracle-crossing-composition/pool8/physical.py at 7e477d58). Diagnostic only: no
production change, adoption or release gate.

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

RECIPE = "bench-fully-paid-pool-x4"
REGISTRATION = HERE / "README.md"
SHIPPED_SHA = "a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0"  # v0.5.24 (tag py-0.5.24)
SHIPPED_BUILD = "0.5.24"
PIN_BUILD = "pin"
# arm: (binary, child arm, build)
ARM_SPEC = {
    "SCa0nL": ("oracle", "SCa0nL", "oracle"),
    "PCa0nL": ("oracle", "PCa0nL", "oracle"),
    "RL": ("real-pin", "L", PIN_BUILD),
    "PRL": ("real-pin", "PL", PIN_BUILD),
    "SH": ("real-shipped", "R", SHIPPED_BUILD),
    "SHL": ("real-shipped", "L", SHIPPED_BUILD),
    "PSHL": ("real-shipped", "PL", SHIPPED_BUILD),
}
ARMS = tuple(ARM_SPEC)
ORACLE_ARMS = ("SCa0nL", "PCa0nL")
REAL_ARMS = ("RL", "PRL", "SH", "SHL", "PSHL")
POOLED = ("PCa0nL", "PRL", "PSHL")
COPY_OUT = ("SH",)
CONTROL = "PRL"  # the temperature check's reference
WORKERS = 9

CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # the i9-10900K's nominal (reference-cycle) rate
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
# perf scales the memory controller's counts; a bare count is 64-byte lines (bench/imc.py)
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

THREADS = 10
ROUNDS = 12
SEED = 20261208
TIMEOUT_S = 180.0
SMOKE_THREADS = 8  # (as pool8: below this the smoke corpus engages no Open block)
SMOKE_ROUNDS = 2

DECODED_BYTES = 838_800_784
THRESHOLD_S = 0.08388  # 10 GB/s for 838,800,784 decoded bytes
TEMP_VOID_C = 5.0
CROSS_ROUNDS = 8
MEASUREMENT_CAP_S = 2400.0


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


def extract_shipped(root: Path) -> tuple[Path, dict[str, Any]]:
    """v0.5.24's tree under target/, unmodified, with this investigation's real child beside it
    (its dependency path rewritten to the extracted tree, Cargo.shipped.lock as its lock)."""
    git = lambda *a, **k: subprocess.run(["git", "-C", str(root), *a], capture_output=True, text=True, **k)
    if git("cat-file", "-e", f"{SHIPPED_SHA}^{{commit}}").returncode != 0:
        git("fetch", "--no-tags", "origin", "refs/tags/py-0.5.24")
        if git("cat-file", "-e", f"{SHIPPED_SHA}^{{commit}}").returncode != 0:
            raise InvalidRun(f"v0.5.24 commit {SHIPPED_SHA} is not available")
    tree = git("rev-parse", f"{SHIPPED_SHA}^{{tree}}").stdout.strip()
    where = root / "target" / "fully-paid-pool-x4" / f"shipped-{SHIPPED_SHA[:12]}"
    if where.exists():
        shutil.rmtree(where)
    (where / "mibz2").mkdir(parents=True)
    archive = subprocess.Popen(["git", "-C", str(root), "archive", SHIPPED_SHA], stdout=subprocess.PIPE)
    untar = subprocess.run(["tar", "-x", "-C", str(where / "mibz2")], stdin=archive.stdout)
    archive.stdout.close()
    if archive.wait() != 0 or untar.returncode != 0:
        raise InvalidRun("could not extract v0.5.24")
    child_dir = where / "child"
    shutil.copytree(HERE / "real" / "src", child_dir / "src")
    manifest = (HERE / "real" / "Cargo.toml").read_text()
    if manifest.count('path = "../../../.."') != 1:
        raise InvalidRun("real child manifest has no single root path to rewrite")
    (child_dir / "Cargo.toml").write_text(manifest.replace('path = "../../../.."', 'path = "../mibz2"'))
    shutil.copyfile(HERE / "real" / "Cargo.shipped.lock", child_dir / "Cargo.lock")
    return child_dir, {"commit": SHIPPED_SHA, "tree": tree, "path": str(where)}


def build(root: Path) -> tuple[dict[str, Path], dict[str, Any]]:
    """Build the three children (`--locked --release`): the oracle child and the real child on
    the pin's root crate, and the real child on v0.5.24."""
    env = clean_env()
    shipped_dir, shipped = extract_shipped(root)
    bins: dict[str, Path] = {}
    for name, manifest, target in (
        ("oracle", HERE / "oracle" / "Cargo.toml", "fully-paid-pool-x4-oracle"),
        ("real-pin", HERE / "real" / "Cargo.toml", "fully-paid-pool-x4-real"),
        ("real-shipped", shipped_dir / "Cargo.toml", "fully-paid-pool-x4-real"),
    ):
        bins[name] = base._cargo_build_artifact(
            ["cargo", "build", "--manifest-path", str(manifest), "--locked", "--release"],
            target_name=target,
            target_kind="bin",
            cwd=manifest.parent,
            env=env,
        )
    info = {n: {"path": str(p), "sha256": base.sha256_file(p)} for n, p in bins.items()}
    info["shipped_source"] = shipped
    return bins, info


def schedule(rounds: int) -> list[list[str]]:
    """Every arm once per round, in a seeded random order (complete paired rounds)."""
    return [random.Random(SEED + r).sample(list(ARMS), len(ARMS)) for r in range(rounds)]


def child_cmd(bins: dict[str, Path], arm: str, corpus: Path, threads: int, sha: str) -> list[str]:
    binary, child_arm, build_name = ARM_SPEC[arm]
    cmd = [str(bins[binary]), str(corpus), str(threads), child_arm, sha]
    if binary != "oracle":
        cmd.append(build_name)
    return cmd


def run(out: Path, *, smoke: bool, root: Path = base.ROOT) -> int:
    """Run the frozen attempt into `out` and score it."""
    out.mkdir(parents=True, exist_ok=True)
    threads = SMOKE_THREADS if smoke else THREADS
    rounds = SMOKE_ROUNDS if smoke else ROUNDS
    if not smoke:
        base.check_baseline_env()
    git = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    (out / "commits.txt").write_text(
        f"head {git['head']}\nperformance_fingerprint {git['performance_fingerprint']}\nshipped {SHIPPED_SHA}\n"
    )
    host = base.check_host(out, require_i9=not smoke, require_perf=False)
    bins, bin_info = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    imc = imc_preflight()
    print(f"memory-controller counters: {imc}", flush=True)
    with tempfile.TemporaryDirectory(prefix="mibz2-fully-paid-pool-x4-") as tmp_s:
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
            "arm_spec": ARM_SPEC,
            "imc": imc,
            "corpus_sha256": base.sha256_file(corpus),
            "reference": ref,
            "binaries": bin_info,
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
                    cmd = child_cmd(bins, arm, corpus, threads, ref["sha256"])
                    idle = imc_idle() if imc["ok"] else None
                    temp = package_temp_c()
                    with tempfile.TemporaryDirectory(prefix="fully-paid-perf-") as fd:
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
    plans: dict[str, set] = {}
    blocks = set()
    for (r, a), row in sorted(seen.items()):
        c = row["child"]
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"round {r} {a}: failed child")
            continue
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"]:
            problems.append(f"round {r} {a}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"round {r} {a}: invalid wall")
        build_name = ARM_SPEC[a][2]
        plans.setdefault(build_name, set()).add(
            (c["threads"], c["window"], c["lazy"], c["service"], c["pipelined"])
        )
        blocks.add(c["blocks"])
        want_path = f"pool({WORKERS if not smoke else SMOKE_THREADS - 1} workers + delivering thread)" if a in POOLED else "stream"
        if c.get("timed_path") != want_path:
            problems.append(f"round {r} {a}: timed path {c.get('timed_path')}, expected {want_path}")
        if a in POOLED and c.get("candidates") != c.get("blocks"):
            problems.append(f"round {r} {a}: {c.get('candidates')} pool candidates for {c.get('blocks')} blocks")
        if not c.get("layout"):
            problems.append(f"round {r} {a}: no thread layout recorded")
        want = c["out"] if a in COPY_OUT else 0
        if c.get("copied_bytes") != want:
            problems.append(f"round {r} {a}: reader copied {c.get('copied_bytes')} B, expected {want}")
        if a in ORACLE_ARMS:
            x = c["crossing"]
            lanes = c["c_record"]["walk_lanes"]
            if x["walk"] != "codes" or x["missing"] or x["bad"] or x["record_refused"]:
                problems.append(f"round {r} {a}: supplied information missing or inconsistent {x}")
            if x["supplied"] != lanes or (not smoke and lanes == 0):
                problems.append(f"round {r} {a}: supplied {x['supplied']} of {lanes} four-lane blocks")
            ct = c["c_timed"]
            if ct["replay_lanes"] != lanes or ct["constructed"] != 0 or ct["replay_fallback"] != 0:
                problems.append(f"round {r} {a}: construction not supplied, a replay fell back, or routing changed")
            if ct["replay_edge_copy_bytes"] != 0:
                problems.append(f"round {r} {a}: scratch copy not skipped")
            if c.get("per_pass") is not False:
                problems.append(f"round {r} {a}: per-byte count present")
            if c.get("traced") is not False:
                problems.append(f"round {r} {a}: traced")
        elif c.get("build") != build_name:
            problems.append(f"round {r} {a}: build {c.get('build')}, expected {build_name}")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
    for b, p in plans.items():
        if len(p) != 1:
            problems.append(f"decoder plan differs between {b} children: {sorted(p)}")
    if len(blocks) != 1:
        problems.append(f"arms disagree on the block count: {sorted(blocks)}")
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
    out_bytes = by[CONTROL][0]["child"]["out"]
    summary: dict[str, Any] = {"threshold_s": THRESHOLD_S, "arms": {}, "imc": prov.get("imc")}
    for a in ARMS:
        known = [t for t in temps[a] if t is not None]
        med = statistics.median(wall[a])
        summary["arms"][a] = {
            "median_wall_s": med,
            "gb_per_s": out_bytes / med / 1e9,
            "margin_to_threshold_s": THRESHOLD_S - med,
            "rounds_at_or_below_threshold": sum(w <= THRESHOLD_S for w in wall[a]),
            "min_wall_s": min(wall[a]),
            "max_wall_s": max(wall[a]),
            "median_clock_ghz": median_or_none([clock_ghz(by[a][r]) for r in range(rounds)]),
            "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok else None,
            "median_temp_c_before": statistics.median(known) if known else None,
            "median_cpu_s": statistics.median(by[a][r]["user_s"] + by[a][r]["sys_s"] for r in range(rounds)),
            "median_maxrss_kib": statistics.median(by[a][r]["maxrss_kib"] for r in range(rounds)),
        }
    t_ctl = summary["arms"][CONTROL]["median_temp_c_before"]
    void = [
        f"{a} median package temperature differs from {CONTROL} by more than 5 C"
        for a in ARMS
        if summary["arms"][a]["median_temp_c_before"] is not None
        and t_ctl is not None
        and abs(summary["arms"][a]["median_temp_c_before"] - t_ctl) > TEMP_VOID_C
    ]
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}

    pairs = (
        ("PRL", "RL"), ("PSHL", "SHL"), ("PRL", "PCa0nL"), ("RL", "SCa0nL"), ("PCa0nL", "SCa0nL"),
        ("SH", "SHL"), ("RL", "SHL"), ("PRL", "PSHL"), ("PRL", "SH"), ("PSHL", "SH"),
    )
    ratios = {f"{a}/{b}": paired_ratio_ci(wall[a], wall[b]) for a, b in pairs}
    diffs_ms = {f"{a}-{b}": tuple(x * 1e3 for x in paired_diff_ci(wall[a], wall[b])) for a, b in pairs}
    bdiffs = (
        {f"{a}-{b}": tuple(x / 1e9 for x in paired_diff_ci(dbytes[a], dbytes[b])) for a, b in pairs}
        if bytes_ok
        else None
    )
    summary["ratios"] = ratios
    summary["differences_ms"] = diffs_ms
    summary["dram_differences_gb"] = bdiffs

    def crossing(a: str) -> str:
        s = summary["arms"][a]
        ok = s["median_wall_s"] <= THRESHOLD_S and s["rounds_at_or_below_threshold"] >= CROSS_ROUNDS
        return "CROSSES" if ok else "NO-CROSSING"

    primary = cls(ratios["PRL/RL"], "POOL-FASTER", "POOL-SLOWER", "POOL-UNRESOLVED")
    shipped = cls(ratios["PSHL/SHL"], "POOL-FASTER", "POOL-SLOWER", "POOL-UNRESOLVED")
    summary["verdict"] = {
        "pin": primary,
        "pin_crossing": crossing("PRL"),
        "shipped": shipped,
        "shipped_crossing": crossing("PSHL"),
    }
    tag = "SMOKE " if smoke else ""
    m = lambda a: summary["arms"][a]["median_wall_s"] * 1e3
    r = lambda k: f"{ratios[k][0]:.4f} [{ratios[k][1]:.4f}, {ratios[k][2]:.4f}]"
    gb = lambda a: (summary["arms"][a]["median_decode_bytes"] or float("nan")) / 1e9
    outcome = (
        f"{tag}VALID: pin {primary}, {crossing('PRL')}; v0.5.24 {shipped}, {crossing('PSHL')}; "
        f"fully real pool against fully real stream, lent: PRL/RL {r('PRL/RL')} ({m('PRL'):.2f} against {m('RL'):.2f} ms), "
        f"PSHL/SHL {r('PSHL/SHL')} ({m('PSHL'):.2f} against {m('SHL'):.2f} ms); "
        f"restoring construction and codes and order: PRL/PCa0nL {r('PRL/PCa0nL')} ({m('PCa0nL'):.2f} ms supplied), "
        f"RL/SCa0nL {r('RL/SCa0nL')} ({m('SCa0nL'):.2f} ms supplied); "
        f"shipped default SH {m('SH'):.2f} ms (SH/SHL {r('SH/SHL')}); "
        f"DRAM per decode GB: " + ", ".join(f"{a} {gb(a):.3f}" for a in ARMS)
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
