#!/usr/bin/env python3
"""Frozen physical i9 test of lead 9, lead 6b's late output origin under lent delivery
(decoder-composition--lent-late-origin).

Registration: research/composition-probes/lent-late-origin/README.md (frozen before data).
Recipe: `just bench-lent-late-origin` (physical.sh). Lead 6b's scorer
(../rle1-output-origin/physical.py at 46dc6fdd) with two lent arms, their lending checks and
the decision rule in the registration. Diagnostic only: no production change,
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

RECIPE = "bench-lent-late-origin"
REGISTRATION = HERE / "README.md"
CONTROL = "AL"
ARMS = ("AL", "CL")
WALKS = {"AL": "codes", "CL": "codes"}
ORIGINS = {"AL": "zero", "CL": "late"}
SKIP_COPY = ("AL", "CL")
LEND = ("AL", "CL")
CHALLENGERS = ("CL",)
# the lend run's SCa0L round range (oracle-crossing-lend, run-20261207T024202Z): a control
# outside it, or crossing in fewer than CELL_MIN_ROUNDS rounds, is a changed cell
CELL_RANGE_S = (0.077607, 0.089081)
CELL_MIN_ROUNDS = 8
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
# perf scales the memory controller's counts; a bare count is 64-byte lines (bench/imc.py)
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

THREADS = 10
ROUNDS = 12
SEED = 20261210
TIMEOUT_S = 180.0
SMOKE_THREADS = 8
SMOKE_ROUNDS = 3

DECODED_BYTES = 838_800_784
THRESHOLD_S = 0.08388  # 10 GB/s for 838,800,784 decoded bytes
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
        target_name="lent-late-origin",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return screen, {"lent_late_origin": {"path": str(screen), "sha256": base.sha256_file(screen)}}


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
        "rates_bps": {k: e["bytes"] / dt for k, e in parsed.items()},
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
    with tempfile.TemporaryDirectory(prefix="mibz2-lent-late-origin-") as tmp_s:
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
                    with tempfile.TemporaryDirectory(prefix="origin-perf-") as fd:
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
                                ",".join(IMC_EVENTS),
                                "--",
                                *cmd,
                                "--perf-ctl-fifo",
                                str(ctl),
                                "--perf-ack-fifo",
                                str(ack),
                            ]
                        res = child(cmd, TIMEOUT_S)
                        imc_row = (
                            parse_imc(perf_csv.read_text())
                            if imc["ok"] and perf_csv.exists()
                            else None
                        )
                    row = {"round": r, "position": pos, "arm": arm, "temp_c_before": temp}
                    row |= {k: res[k] for k in ("rc", "timed_out", "user_s", "sys_s", "maxrss_kib")}
                    row["imc"] = imc_row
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
    lanes_seen = set()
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
        lanes_seen.add(lanes)
        want_copy = 0 if a in LEND else ref["out"]
        if c.get("lend") != (a in LEND):
            problems.append(f"round {r} {a}: delivery path {c.get('lend')}")
        if c["copied_bytes"] != want_copy or c["discarded_bytes"] != 0:
            problems.append(f"round {r} {a}: caller copy {c['copied_bytes']} of {want_copy} B")
        o = c["origin"]
        if o["origin"] != ORIGINS[a]:
            problems.append(f"round {r} {a}: origin {o['origin']}")
        if o["normalized"]:
            problems.append(f"round {r} {a}: {o['normalized']} late blocks copied for read_block")
        if ORIGINS[a] == "zero":
            if o["padded"] or o["offset_delivered"] or o["offset_lent"]:
                problems.append(f"round {r} {a}: a zero-origin arm placed late {o}")
        else:
            if o["padded"] != lanes:
                problems.append(f"round {r} {a}: {o['padded']} of {lanes} blocks finished late")
            if o["offset_delivered"] > o["padded"]:
                problems.append(f"round {r} {a}: more offset deliveries than late blocks {o}")
            if a in LEND and o["offset_lent"] != o["offset_delivered"]:
                problems.append(f"round {r} {a}: an offset block was not lent from its start {o}")
        if ORIGINS[a] == "supplied":
            if o["gap_supplied"] != o["padded"] or o["gap_missing"] or o["guard_trips"]:
                problems.append(f"round {r} {a}: supplied start missing or short {o}")
        elif o["gap_supplied"] or o["gap_missing"]:
            problems.append(f"round {r} {a}: a recorded start used outside B {o}")
    if len(lanes_seen) > 1:
        problems.append(f"four-lane block counts differ between children {sorted(lanes_seen)}")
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


def decode_bytes_event(row: dict[str, Any], event: str) -> float | None:
    """`decode_bytes` for one IMC event (reads or writes), idle-corrected by its own rate."""
    m, idle = row.get("imc"), row.get("imc_idle")
    if not m or not idle or "rates_bps" not in idle:
        return None
    e = m[event]
    if e["enabled_pct"] is not None and e["enabled_pct"] < 99.5:
        return None
    return e["bytes"] - idle["rates_bps"][event] * row["child"]["wall"]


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
    ev = {
        a: {e: [decode_bytes_event(by[a][r], e) for r in range(rounds)] for e in IMC_EVENTS}
        for a in ARMS
    }
    for a in ARMS:
        ct = [by[a][r]["child"]["c_timed"] for r in range(rounds)]
        og = [by[a][r]["child"]["origin"] for r in range(rounds)]
        rss = [by[a][r]["child"]["timed_rss"] for r in range(rounds)]
        peaks = [x["peak_kb"] for x in rss if x["reset"] and x["peak_kb"] is not None]
        known = [t for t in temps[a] if t is not None]
        summary["arms"][a] = {
            "origin": ORIGINS[a],
            "median_wall_s": statistics.median(wall[a]),
            "rounds_at_or_below_threshold": sum(w <= THRESHOLD_S for w in wall[a]),
            "ratio_vs_AL": paired_ratio_ci(wall[a], wall[CONTROL]),
            "median_replay_walk_ns": statistics.median(c["replay_walk_ns"] for c in ct),
            "replay_edge_copy_bytes": ct[0]["replay_edge_copy_bytes"],
            "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok else None,
            "median_decode_bytes_by_event": {
                e: (statistics.median(v) if all(x is not None for x in v) else None)
                for e, v in ev[a].items()
            },
            "median_temp_c_before": statistics.median(known) if known else None,
            "median_timed_peak_rss_kb": statistics.median(peaks) if peaks else None,
            "origin_counts": og[0],
        }
    t_ctl = summary["arms"][CONTROL]["median_temp_c_before"]
    void = [
        f"{a} median package temperature differs from A by more than 5 C"
        for a in ARMS
        if summary["arms"][a]["median_temp_c_before"] is not None
        and t_ctl is not None
        and abs(summary["arms"][a]["median_temp_c_before"] - t_ctl) > TEMP_VOID_C
    ]
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}
    ctl = summary["arms"][CONTROL]
    changed = not (
        CELL_RANGE_S[0] <= ctl["median_wall_s"] <= CELL_RANGE_S[1]
        and ctl["rounds_at_or_below_threshold"] >= CELL_MIN_ROUNDS
    )
    e = summary["arms"]["CL"]
    for a in ARMS:
        x = summary["arms"][a]
        x["crosses"] = (
            x["median_wall_s"] <= THRESHOLD_S
            and x["rounds_at_or_below_threshold"] >= math.ceil(CROSS_ROUND_SHARE * rounds)
        )
        x["margin_ms"] = (THRESHOLD_S - x["median_wall_s"]) * 1e3
    e["bytes_diff_vs_AL"] = paired_diff_ci(dbytes["CL"], dbytes[CONTROL]) if bytes_ok else None
    e["bytes_diff_vs_AL_by_event"] = {
        ev_name: (
            paired_diff_ci(ev["CL"][ev_name], ev[CONTROL][ev_name])
            if all(x is not None for x in ev["CL"][ev_name] + ev[CONTROL][ev_name])
            else None
        )
        for ev_name in IMC_EVENTS
    }
    _, lo, hi = e["ratio_vs_AL"]
    if hi < 1:
        cls = "LENT-ORIGIN-HELPS"
    elif lo > 1:
        cls = "LENT-ORIGIN-HURTS"
    else:
        cls = "LENT-ORIGIN-UNRESOLVED"
    saved_ms = (summary["arms"][CONTROL]["median_wall_s"] - e["median_wall_s"]) * 1e3
    crossing = [a for a in ARMS if summary["arms"][a]["crosses"]]
    lowest = min(crossing, key=lambda a: summary["arms"][a]["median_wall_s"]) if crossing else None
    summary["decision"] = {
        "class": cls,
        "changed_cell": changed,
        "median_saved_ms": saved_ms,
        "crossing": crossing,
        "lowest_crossing_arm": lowest,
    }
    if changed:
        cls += " (CHANGED CELL)"
    if not bytes_ok:
        cls += " (bytes unmeasured)"
    tag = "SMOKE " if smoke else ""
    r_ = e["ratio_vs_AL"]
    outcome = (
        f"{tag}VALID: {cls} (CL/AL {r_[0]:.4f} [{r_[1]:.4f}, {r_[2]:.4f}]; "
        f"median saved {saved_ms:.2f} ms); "
        + ", ".join(
            f"{a} {summary['arms'][a]['median_wall_s'] * 1e3:.2f} ms "
            f"({summary['arms'][a]['rounds_at_or_below_threshold']}/{rounds}"
            f"{', crosses, margin %.2f ms' % summary['arms'][a]['margin_ms'] if summary['arms'][a]['crosses'] else ''})"
            for a in ARMS
        )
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
