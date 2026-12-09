#!/usr/bin/env python3
"""Frozen physical i9 writer-affine output recycling in the whole-block pool (pooled-buffer-affinity-i9).

Registration: research/pooled-division/buffer-affinity/README.md (frozen before data). Recipe:
`just bench-pooled-buffer-affinity` (physical.sh). The child, the perf control and the
memory-controller reading follow the oracle-crossing pool8 run
(research/composition-probes/oracle-crossing-composition/pool8/, e3707869) with the arms and
decision rule of the registration. Diagnostic only: no production change, adoption or release gate.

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

RECIPE = "bench-pooled-buffer-affinity"
REGISTRATION = HERE / "README.md"
# arm -> (pool workers, writer-affine); L = the current shared LIFO, A = writer-affine
ARMS = {"L8": (8, False), "A8": (8, True), "L9": (9, False), "A9": (9, True)}
PAIRS = {8: ("A8", "L8"), 9: ("A9", "L9")}  # (candidate, control) per worker count
CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # the i9-10900K's nominal (reference-cycle) rate
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
# perf scales the memory controller's counts; a bare count is 64-byte lines (bench/imc.py)
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

THREADS = 10  # passed to the pool; it is used only by the whole-input fallback
ROUNDS = 12
SEED = 20261208
TIMEOUT_S = 180.0
PRESPIN_MS = 100
SMOKE_ROUNDS = 3

DECODED_BYTES = 838_800_784
# frozen thresholds (README, decision rule)
TEMP_VOID_C = 5.0
INERT_PP = 0.30  # the owner's screen: affinity must cut other-writer reuse by 30 points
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
    """Build the child (`--locked --release`)."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    exe = base._cargo_build_artifact(
        ["cargo", "build", "--manifest-path", str(HERE / "Cargo.toml"), "--locked", "--release"],
        target_name="pooled-buffer-affinity",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return exe, {"pooled_buffer_affinity": {"path": str(exe), "sha256": base.sha256_file(exe)}}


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
    rounds = SMOKE_ROUNDS if smoke else ROUNDS
    if not smoke:
        base.check_baseline_env()
    git = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    (out / "commits.txt").write_text(
        f"head {git['head']}\nperformance_fingerprint {git['performance_fingerprint']}\n"
    )
    host = base.check_host(out, require_i9=not smoke, require_perf=False)
    exe, bins = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    imc = imc_preflight()
    print(f"memory-controller counters: {imc}", flush=True)
    with tempfile.TemporaryDirectory(prefix="mibz2-pooled-buffer-affinity-") as tmp_s:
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
            "threads": THREADS,
            "rounds": rounds,
            "seed": SEED,
            "arms": {a: list(v) for a, v in ARMS.items()},
            "imc": imc,
            "corpus_sha256": base.sha256_file(corpus),
            "reference": ref,
            "binaries": bins,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        order = schedule(rounds)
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
                    workers, affine = ARMS[arm]
                    cmd = [
                        str(exe),
                        str(corpus),
                        str(THREADS),
                        str(workers),
                        str(int(affine)),
                        ref["sha256"],
                        "--prespin-ms",
                        str(PRESPIN_MS),
                    ]
                    idle = imc_idle() if imc["ok"] else None
                    temp = package_temp_c()
                    with tempfile.TemporaryDirectory(prefix="affinity-perf-") as fd:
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
                    print(
                        f"round {r} {arm}: rc {res['rc']} "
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
    for (r, a), row in sorted(seen.items()):
        c = row["child"]
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"round {r} {a}: failed child")
            continue
        workers, affine = ARMS[a]
        if c.get("workers") != workers or c.get("affinity") is not affine:
            problems.append(
                f"round {r} {a}: ran {c.get('workers')} workers, affinity {c.get('affinity')}"
            )
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"] or c.get("fold_ok") is not True:
            problems.append(f"round {r} {a}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"round {r} {a}: invalid wall")
        if c["timed"]["fallback"] or c["check"]["fallback"]:
            problems.append(f"round {r} {a}: the pool fell back to decode_parallel")
        t = c["timed"]
        if t["same_worker"] + t["other_worker"] + t["no_buffer"] <= 0:
            problems.append(f"round {r} {a}: no buffer picks counted")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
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


def other_share(c: dict[str, Any]) -> float | None:
    """The timed pass's share of reused buffers last written by another worker."""
    t = c["timed"]
    reused = t["same_worker"] + t["other_worker"]
    return t["other_worker"] / reused if reused else None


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
    dbytes = {a: [decode_bytes(by[a][r]) for r in range(rounds)] for a in ARMS}
    bytes_ok = all(v is not None for a in ARMS for v in dbytes[a])
    summary: dict[str, Any] = {"arms": {}, "imc": prov.get("imc"), "verdict": {}}
    for a in ARMS:
        known = [
            by[a][r]["temp_c_before"]
            for r in range(rounds)
            if by[a][r]["temp_c_before"] is not None
        ]
        summary["arms"][a] = {
            "workers": ARMS[a][0],
            "affinity": ARMS[a][1],
            "median_wall_s": statistics.median(wall[a]),
            "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok else None,
            "median_clock_ghz": median_or_none([clock_ghz(by[a][r]) for r in range(rounds)]),
            "median_other_writer_share": median_or_none(
                [other_share(by[a][r]["child"]) for r in range(rounds)]
            ),
            "median_fresh_picks": statistics.median(
                by[a][r]["child"]["timed"]["no_buffer"] for r in range(rounds)
            ),
            "median_cpu_s": statistics.median(
                by[a][r]["user_s"] + by[a][r]["sys_s"] for r in range(rounds)
            ),
            "median_maxrss_kib": statistics.median(by[a][r]["maxrss_kib"] for r in range(rounds)),
            "median_temp_c_before": statistics.median(known) if known else None,
        }
    void = []
    for w, (cand, ctl) in PAIRS.items():
        tc, tl = (
            summary["arms"][cand]["median_temp_c_before"],
            summary["arms"][ctl]["median_temp_c_before"],
        )
        if tc is not None and tl is not None and abs(tc - tl) > TEMP_VOID_C:
            void.append(
                f"{cand} median package temperature differs from {ctl} by more than {TEMP_VOID_C:.0f} C"
            )
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}

    tag = "SMOKE " if smoke else ""
    parts = []
    for w, (cand, ctl) in PAIRS.items():
        ratio = paired_ratio_ci(wall[cand], wall[ctl])
        diff = paired_diff_ci(dbytes[cand], dbytes[ctl]) if bytes_ok else None
        wcls = (
            "AFFINITY-FASTER"
            if ratio[2] < 1
            else ("AFFINITY-SLOWER" if ratio[1] > 1 else "WALL-UNRESOLVED")
        )
        if diff is None:
            bcls = "TRAFFIC-UNMEASURED"
        else:
            bcls = (
                "LESS-TRAFFIC"
                if diff[2] < 0
                else ("MORE-TRAFFIC" if diff[1] > 0 else "TRAFFIC-UNRESOLVED")
            )
        sc = summary["arms"][cand]["median_other_writer_share"]
        sl = summary["arms"][ctl]["median_other_writer_share"]
        inert = sc is None or sl is None or sl - sc < INERT_PP
        summary["verdict"][str(w)] = {
            "wall": wcls,
            "bytes": bcls,
            "wall_ratio": ratio,
            "bytes_diff": diff,
            "inert": inert,
        }
        m = lambda a: summary["arms"][a]["median_wall_s"] * 1e3
        gb = lambda a: summary["arms"][a]["median_decode_bytes"]
        parts.append(
            f"{w} workers: {wcls}, {bcls}{' (INERT)' if inert else ''}; affinity/LIFO "
            f"{ratio[0]:.4f} [{ratio[1]:.4f}, {ratio[2]:.4f}], {cand} {m(cand):.2f} ms, {ctl} {m(ctl):.2f} ms"
            + (
                f"; DRAM {gb(cand) / 1e9:.3f} against {gb(ctl) / 1e9:.3f} GB, difference "
                f"{diff[0] / 1e9:+.3f} [{diff[1] / 1e9:+.3f}, {diff[2] / 1e9:+.3f}] GB"
                if diff
                else ""
            )
            + (
                f"; other-writer reuse {sl:.1%} -> {sc:.1%}"
                if sc is not None and sl is not None
                else ""
            )
        )
    return {"outcome": f"{tag}VALID: " + " | ".join(parts), "problems": [], "summary": summary}


def main() -> int:
    """Command line entry point."""
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("command", choices=("run", "score"))
    ap.add_argument("out", type=Path)
    ap.add_argument("--smoke", action="store_true")
    a = ap.parse_args()
    try:
        if a.command == "run":
            return run(a.out, smoke=a.smoke)
        return score_dir(a.out, smoke=a.smoke)
    except (InvalidRun, base.InvalidRun) as e:
        a.out.mkdir(parents=True, exist_ok=True)
        (a.out / "outcome.txt").write_text(f"INVALID: {e}\n")
        print(f"INVALID: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
