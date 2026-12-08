#!/usr/bin/env python3
"""Frozen physical i9 measurement of kappa for the interval-cut consumer in the fully real pool.

Investigation decoder-composition--interval-cut-real-pool-kappa. Registration: README.md beside
this file (frozen before any i9 timing). Recipe: `just bench-interval-cut-real-pool-kappa`
(physical.sh). The harness is harness/ beside this file. Helpers follow the interval-cut
consumer replication's scorer (research/synthesis/interval-cut-consumer-i9/physical.py).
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

RECIPE = "bench-interval-cut-real-pool-kappa"
REGISTRATION = HERE / "README.md"
HARNESS = HERE / "harness"
ARMS = ("PRL", "POc", "PRc", "PO", "PR")
REPLAYED = ("POc", "PRc", "PO", "PR")
PAID = ("POc", "PRc")
OPEN_TABLE = ("POc", "PO")
RESIDUAL_TABLE = ("PRc", "PR")
# cell: (Open-table arm, residual-table arm)
CELLS = {"paid": ("POc", "PRc"), "supplied": ("PO", "PR")}
PRIMARY = "paid"
THREADS = 10
ROUNDS = 12
REPS = 3
SEED = 20261208
MIN_SUBSTITUTED_SHARE = 0.90
FULL_SHARE = 0.75  # CONVERTS needs kappa >= this share of 1 / workers
TIMEOUT_S = 300.0
MEASUREMENT_CAP_S = 2400.0
DECODED_BYTES = 838_800_784
THRESHOLD_S = 0.08388  # 10 GB/s for 838,800,784 decoded bytes
SMOKE_THREADS = 8
SMOKE_ROUNDS = 1
# references (reported, never part of a verdict): walk-oracle-exchange-rate section 4
STREAM_REAL_SCAN_KAPPA = 0.011
IDEAL_SCAN_KAPPA = (0.098, 0.121)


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


def child(cmd: list[str], timeout: float) -> dict[str, Any]:
    """One fresh child process with per-child rusage."""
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
    """Build the harness (`--locked --release`, its own fat-LTO profile)."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    exe = base._cargo_build_artifact(
        [
            "cargo",
            "build",
            "--manifest-path",
            str(
                root / "research/composition-probes/interval-cut-real-pool-kappa/harness/Cargo.toml"
            ),
            "--locked",
            "--release",
        ],
        target_name="interval-cut-real-pool-kappa",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return exe, {"harness": {"path": str(exe), "sha256": base.sha256_file(exe)}}


def schedule(rounds: int) -> list[tuple[int, int, str]]:
    """(round, position, arm): every arm once a round, in `random.Random(SEED + round)` order."""
    out = []
    for r in range(rounds):
        arms = list(ARMS)
        random.Random(SEED + r).shuffle(arms)
        out.extend((r, pos, arm) for pos, arm in enumerate(arms))
    return out


def parse_reps(stdout: str) -> list[dict[str, Any]] | None:
    """The child's JSON rep lines, or None if any line is malformed."""
    try:
        return [json.loads(line) for line in stdout.splitlines() if line.strip()]
    except ValueError:
        return None


def run(out: Path, *, smoke: bool, root: Path = ROOT) -> int:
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
    exe, bins = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    with tempfile.TemporaryDirectory(prefix="mibz2-interval-cut-real-pool-kappa-") as tmp_s:
        tmp = Path(tmp_s)
        corpus = base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
        ref = base.reference_decompress(corpus)
        if ref["out"] != base.X4_DECODED_BYTES:
            raise InvalidRun(f"wikidata x4 decodes to {ref['out']} bytes")
        provenance = {
            "recipe": RECIPE,
            "smoke": smoke,
            "git": after,
            "registration_sha256": base.sha256_file(REGISTRATION),
            "physical_py_sha256": base.sha256_file(Path(__file__)),
            "threads": threads,
            "workers": threads - 1,
            "rounds": rounds,
            "reps": REPS,
            "arms": list(ARMS),
            "corpus_sha256": base.sha256_file(corpus),
            "reference": ref,
            "binaries": bins,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for r, pos, arm in schedule(rounds):
                if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                    capped = True
                    print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                    break
                cmd = [str(exe), arm, str(corpus), str(threads), str(REPS), ref["sha256"]]
                temp = package_temp_c()
                res = child(cmd, TIMEOUT_S)
                row = {"round": r, "position": pos, "arm": arm, "temp_c_before": temp}
                row |= {k: res[k] for k in ("rc", "timed_out", "user_s", "sys_s", "maxrss_kib")}
                row["reps"] = parse_reps(res["stdout"])
                if res["rc"] != 0 or row["reps"] is None:
                    row["stderr"] = res["stderr"]
                raw.write(json.dumps(row) + "\n")
                raw.flush()
                walls = [round(x["wall_ns"] / 1e6, 2) for x in row["reps"] or []]
                print(f"round {r} {arm:>4}: rc {res['rc']} wall_ms {walls}", flush=True)
        base.save_json(
            out / "measurement.json",
            {"seconds": time.monotonic() - t0, "cap_s": MEASUREMENT_CAP_S, "capped": capped},
        )
    return score_dir(out, smoke=smoke)


def walk_total(rep: dict[str, Any]) -> int:
    """Summed worker walk plus edge copy (the exchange-rate record's total), any arm."""
    if rep["arm"] == "PRL":
        return rep["walk_ns"]
    return rep["replay_walk_ns"] + rep["replay_edge_copy_ns"]


def walk_only(rep: dict[str, Any]) -> int:
    """Summed worker walk without the edge copy, any arm."""
    return rep["walk_ns"] if rep["arm"] == "PRL" else rep["replay_walk_ns"]


def admitted_of(rep: dict[str, Any]) -> int:
    """Blocks Open admitted in the process's first pass (record, or PRL's real first pass)."""
    return rep["record_admitted"]


def validate(rows: list[dict[str, Any]], prov: dict[str, Any]) -> list[str]:
    """Frozen VOID checks (README, VOID); an empty list is a valid attempt."""
    problems = []
    expected = {(r, a) for r in range(prov["rounds"]) for a in ARMS}
    seen: dict[tuple[int, str], dict[str, Any]] = {}
    for row in rows:
        key = (row["round"], row["arm"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} processes")
        return problems
    admitted, lanes, blocks = set(), set(), set()
    for (r, a), row in sorted(seen.items()):
        reps = row["reps"]
        if row["rc"] != 0 or row["timed_out"] or reps is None:
            problems.append(f"round {r} {a}: failed child")
            continue
        if len(reps) != prov["reps"]:
            problems.append(f"round {r} {a}: {len(reps)} rep lines")
            continue
        for x in reps:
            if x["arm"] != a or x["threads"] != prov["threads"] or x["workers"] != prov["workers"]:
                problems.append(f"round {r} {a}: rep reports arm {x['arm']} threads {x['threads']}")
            if x["blocks"] != x["candidates"] or x["out"] != prov["reference"]["out"]:
                problems.append(f"round {r} {a}: candidates or bytes differ from the blocks")
            if x["paid"] != (a in PAID):
                problems.append(f"round {r} {a}: paid flag {x['paid']}")
            blocks.add(x["blocks"])
            admitted.add(admitted_of(x))
            if a == "PRL":
                if x["replay_lanes"] or x["replay_fallback"] or x["walk_lanes"] == 0:
                    problems.append(f"round {r} PRL: replayed or vacuous walk")
                if (
                    x["walk_lanes"] != x["record_walk_lanes"]
                    or x["construct_admitted"] != x["record_admitted"]
                ):
                    problems.append(f"round {r} PRL: timed and first-pass Open blocks differ")
                lanes.add(x["walk_lanes"])
                continue
            if x["replay_fallback"] or x["check_replay_fallback"] or x["replay_lanes"] == 0:
                problems.append(f"round {r} {a}: fallback or vacuous replay")
            if not x["replay_lanes"] == x["check_replay_lanes"] == x["record_admitted"]:
                problems.append(
                    f"round {r} {a}: replay_lanes {x['replay_lanes']}, check_replay_lanes "
                    f"{x['check_replay_lanes']} and record_admitted {x['record_admitted']} differ"
                )
            if x["walk_lanes"] or x["walk_fallback"] or x["check_walk_lanes"]:
                problems.append(f"round {r} {a}: a replayed block missed the store")
            paid = x["construct_admitted"]
            if a in PAID and not (paid == x["replay_lanes"] == x["check_construct_admitted"]):
                problems.append(
                    f"round {r} {a}: paid construction on {paid} of {x['replay_lanes']} blocks"
                )
            if a not in PAID and (paid or x["check_construct_admitted"]):
                problems.append(f"round {r} {a}: construction ran on {paid} supplied blocks")
            lanes.add(x["replay_lanes"])
        sub = reps[0]["substituted"]
        if a not in RESIDUAL_TABLE and sub != 0:
            problems.append(f"round {r} {a} substituted {sub}")
        if a in RESIDUAL_TABLE and sub < MIN_SUBSTITUTED_SHARE * reps[0]["record_admitted"]:
            problems.append(
                f"round {r} {a} substituted {sub} of {reps[0]['record_admitted']} blocks"
            )
    if len(admitted) > 1 or len(lanes) > 1 or len(blocks) > 1:
        problems.append(
            f"Open blocks {sorted(admitted)}, walked {sorted(lanes)} or blocks {sorted(blocks)} vary"
        )
    return problems


def per_process(row: dict[str, Any]) -> dict[str, float]:
    """Per process: the median over its reps of each quantity."""
    reps = row["reps"]
    return {
        "wall_ns": statistics.median(x["wall_ns"] for x in reps),
        "total_ns": statistics.median(walk_total(x) for x in reps),
        "walk_ns": statistics.median(walk_only(x) for x in reps),
        "copy_ns": statistics.median(x["replay_edge_copy_ns"] for x in reps),
        "construct_ns": statistics.median(x["construct_admitted_ns"] for x in reps),
        "construct_blocks": reps[0]["construct_admitted"],
        "cpu_s": row["user_s"] + row["sys_s"],
        # process CPU outside the timed walk, copy and construction, per rep (the record and
        # check passes are the same work in both arms of a cell, so they cancel in differences)
        "other_cpu_ns": statistics.median(
            x["cpu_ns"]
            - x["walk_ns"]
            - x["replay_walk_ns"]
            - x["replay_edge_copy_ns"]
            - x["construct_admitted_ns"]
            - x["construct_refused_ns"]
            for x in reps
        ),
    }


def interval(xs: list[float]) -> tuple[float, float, float]:
    """Mean and two-sided 95% t-interval of `xs`."""
    n = len(xs)
    m = statistics.fmean(xs)
    if n < 2:
        return m, float("nan"), float("nan")
    h = t_crit_95(n - 1) * statistics.stdev(xs) / math.sqrt(n)
    return m, m - h, m + h


def classify(kappa: float, lo: float, hi: float, d_total: float, workers: int) -> str:
    """The frozen outcome class of one cell (README, decision rule)."""
    if not d_total > 0:
        return "NO-WALK-SAVING"
    if hi < 0:
        return "REVERSES"
    if not lo > 0:
        return "MASKED"
    if kappa >= FULL_SHARE / workers:
        return "CONVERTS"
    return "PARTIAL"


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule."""
    problems = validate(rows, prov)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    P = {(row["round"], row["arm"]): per_process(row) for row in rows}
    temps = {(row["round"], row["arm"]): row["temp_c_before"] for row in rows}
    rounds = range(prov["rounds"])
    workers = prov["workers"]
    first = next(row for row in rows if row["arm"] == "PRL")["reps"][0]
    blocks, admitted = first["blocks"], first["record_admitted"]
    arms = {}
    for a in ARMS:
        wall = statistics.median(P[(r, a)]["wall_ns"] for r in rounds)
        known = [temps[(r, a)] for r in rounds if temps[(r, a)] is not None]
        arms[a] = {
            "median_wall_ms": wall / 1e6,
            "gb_per_s": DECODED_BYTES / wall,
            "rounds_at_or_under_83_88": sum(
                P[(r, a)]["wall_ns"] <= THRESHOLD_S * 1e9 for r in rounds
            ),
            "median_walk_plus_copy_ms": statistics.median(P[(r, a)]["total_ns"] for r in rounds)
            / 1e6,
            "median_walk_ms": statistics.median(P[(r, a)]["walk_ns"] for r in rounds) / 1e6,
            "median_edge_copy_ms": statistics.median(P[(r, a)]["copy_ns"] for r in rounds) / 1e6,
            "median_construct_ms": statistics.median(P[(r, a)]["construct_ns"] for r in rounds)
            / 1e6,
            "construct_blocks": P[(0, a)]["construct_blocks"],
            "median_process_cpu_s": statistics.median(P[(r, a)]["cpu_s"] for r in rounds),
            "median_temp_c_before": statistics.median(known) if known else None,
        }
    cells = {}
    for name, (o, s) in CELLS.items():
        dw = [P[(r, o)]["wall_ns"] - P[(r, s)]["wall_ns"] for r in rounds]
        dt = [P[(r, o)]["total_ns"] - P[(r, s)]["total_ns"] for r in rounds]
        dwalk = [P[(r, o)]["walk_ns"] - P[(r, s)]["walk_ns"] for r in rounds]
        mdw, mdt = statistics.median(dw), statistics.median(dt)
        mean, lo, hi = interval(dw)
        kappa = mdw / mdt if mdt > 0 else float("nan")
        kappa_lo = lo / mdt if mdt > 0 else float("nan")
        kappa_hi = hi / mdt if mdt > 0 else float("nan")
        dcon = [P[(r, s)]["construct_ns"] - P[(r, o)]["construct_ns"] for r in rounds]
        doth = [P[(r, s)]["other_cpu_ns"] - P[(r, o)]["other_cpu_ns"] for r in rounds]
        con_mean, con_lo, con_hi = interval(dcon)
        oth_mean, oth_lo, oth_hi = interval(doth)
        ratio = paired_ratio_ci(
            [P[(r, s)]["wall_ns"] for r in rounds], [P[(r, o)]["wall_ns"] for r in rounds]
        )
        cells[name] = {
            "open_arm": o,
            "residual_arm": s,
            "class": classify(kappa, lo, hi, mdt, workers),
            "kappa": kappa,
            "kappa_interval": [kappa_lo, kappa_hi],
            "full_conversion_kappa": 1 / workers,
            "kappa_share_of_full": kappa * workers,
            "median_wall_saving_ms": mdw / 1e6,
            "mean_wall_saving_ms": mean / 1e6,
            "wall_saving_interval_ms": [lo / 1e6, hi / 1e6],
            "median_walk_plus_copy_saving_ms": mdt / 1e6,
            "median_walk_saving_ms": statistics.median(dwalk) / 1e6,
            "walk_saving_per_block_us": statistics.median(dwalk) / admitted / 1e3,
            "rounds_residual_wall_faster": sum(d > 0 for d in dw),
            "rounds_residual_walk_faster": sum(d > 0 for d in dwalk),
            "wall_ratio_residual_over_open": list(ratio),
            # contention difference (residual minus Open; negative = the residual makes the
            # identical work cheaper)
            "contention_construct_ms": [con_mean / 1e6, con_lo / 1e6, con_hi / 1e6],
            "contention_other_cpu_ms": [oth_mean / 1e6, oth_lo / 1e6, oth_hi / 1e6],
        }
    replay_cost = paired_ratio_ci(
        [P[(r, "POc")]["wall_ns"] for r in rounds], [P[(r, "PRL")]["wall_ns"] for r in rounds]
    )
    supplied_gain = paired_ratio_ci(
        [P[(r, "PO")]["wall_ns"] for r in rounds], [P[(r, "PRL")]["wall_ns"] for r in rounds]
    )
    prim, sec = cells[PRIMARY], cells["supplied"]
    summary = {
        "threads": prov["threads"],
        "workers": workers,
        "blocks": blocks,
        "open_admitted": admitted,
        "rounds": prov["rounds"],
        "reps": prov["reps"],
        "arms": arms,
        "cells": cells,
        "POc_over_PRL": list(replay_cost),
        "PO_over_PRL": list(supplied_gain),
        "c_paid_per_block_us": arms["POc"]["median_construct_ms"] * 1e3 / admitted,
        "c_prl_per_block_us": arms["PRL"]["median_construct_ms"] * 1e3 / admitted,
        "reference_kappa": {
            "stream_real_scanning": STREAM_REAL_SCAN_KAPPA,
            "stream_ideal_scanning": list(IDEAL_SCAN_KAPPA),
        },
    }
    tag = "SMOKE " if smoke else ""
    outcome = (
        f"{tag}VALID: paid {prim['class']} (kappa {prim['kappa']:.3f} "
        f"[{prim['kappa_interval'][0]:.3f}, {prim['kappa_interval'][1]:.3f}], "
        f"{prim['kappa_share_of_full']:.2f} of 1/{workers}; wall saving "
        f"{prim['median_wall_saving_ms']:.2f} ms of {prim['median_walk_plus_copy_saving_ms']:.2f} ms "
        f"summed walk+copy); supplied {sec['class']} (kappa {sec['kappa']:.3f} "
        f"[{sec['kappa_interval'][0]:.3f}, {sec['kappa_interval'][1]:.3f}]); "
        f"PRL {arms['PRL']['median_wall_ms']:.2f} ms"
    )
    return {"outcome": outcome, "problems": [], "summary": summary}


def finite(v: Any) -> Any:
    """`v` with every non-finite float replaced by None (JSON has no NaN; a one-round smoke)."""
    if isinstance(v, float) and not math.isfinite(v):
        return None
    if isinstance(v, dict):
        return {k: finite(x) for k, x in v.items()}
    if isinstance(v, (list, tuple)):
        return [finite(x) for x in v]
    return v


def score_dir(out: Path, *, smoke: bool = False) -> int:
    """Score `out` and write score.json and outcome.txt."""
    prov = json.loads((out / "provenance.json").read_text())
    rows = [json.loads(line) for line in (out / "raw_runs.jsonl").read_text().splitlines() if line]
    res = finite(score(rows, prov, smoke=smoke))
    base.save_json(out / "score.json", res)
    (out / "outcome.txt").write_text(res["outcome"] + "\n")
    print(json.dumps(res["summary"], indent=1))
    print(res["outcome"])
    return 0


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
