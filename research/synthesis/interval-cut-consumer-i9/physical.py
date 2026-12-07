#!/usr/bin/env python3
"""Frozen physical i9 replication of the interval-cut emitter consumer screen.

Investigation grothendieckian-synthesis--interval-cut-consumer-i9. Registration: README.md
beside this file (frozen before i9 timing). Recipe: `just bench-interval-cut-consumer-i9`
(physical.sh). The harness is research/synthesis/interval-cut-emitter-consumer/harness,
unchanged. Diagnostic only: no production change, adoption or release gate.

    python3 physical.py run OUT_DIR [--smoke]
    python3 physical.py score OUT_DIR [--smoke]
"""

from __future__ import annotations

import argparse
import json
import os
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

RECIPE = "bench-interval-cut-consumer-i9"
REGISTRATION = HERE / "README.md"
HARNESS = ROOT / "research/synthesis/interval-cut-emitter-consumer/harness"
A, B = "open", "residual"
THREADS = 10
PAIRS = 9
REPS = 3
WINS_NEEDED = 7
MIN_SUBSTITUTED_SHARE = 0.90
TIMEOUT_S = 300.0
MEASUREMENT_CAP_S = 1500.0
SMOKE_THREADS = 8
SMOKE_PAIRS = 3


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
    """Build the unchanged emitter consumer harness (`--locked --release`)."""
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
            str(root / "research/synthesis/interval-cut-emitter-consumer/harness/Cargo.toml"),
            "--locked",
            "--release",
        ],
        target_name="interval-cut-emitter-consumer",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return exe, {"harness": {"path": str(exe), "sha256": base.sha256_file(exe)}}


def schedule(pairs: int) -> list[tuple[int, int, str]]:
    """(pair, position, arm): even pairs run A then B, odd pairs B then A."""
    out = []
    for p in range(pairs):
        arms = (A, B) if p % 2 == 0 else (B, A)
        out.extend((p, pos, arm) for pos, arm in enumerate(arms))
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
    pairs = SMOKE_PAIRS if smoke else PAIRS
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
    with tempfile.TemporaryDirectory(prefix="mibz2-interval-cut-consumer-i9-") as tmp_s:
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
            "pairs": pairs,
            "reps": REPS,
            "corpus_sha256": base.sha256_file(corpus),
            "reference": ref,
            "binaries": bins,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for p, pos, arm in schedule(pairs):
                if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                    capped = True
                    print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                    break
                cmd = [str(exe), arm, str(corpus), str(threads), str(REPS), ref["sha256"]]
                temp = package_temp_c()
                res = child(cmd, TIMEOUT_S)
                row = {"pair": p, "position": pos, "arm": arm, "temp_c_before": temp}
                row |= {k: res[k] for k in ("rc", "timed_out", "user_s", "sys_s", "maxrss_kib")}
                row["reps"] = parse_reps(res["stdout"])
                if res["rc"] != 0 or row["reps"] is None:
                    row["stderr"] = res["stderr"]
                raw.write(json.dumps(row) + "\n")
                raw.flush()
                walk = [r["replay_walk_ns"] for r in row["reps"] or []]
                print(f"pair {p} {arm:>8}: rc {res['rc']} walk_ns {walk}", flush=True)
        base.save_json(
            out / "measurement.json",
            {"seconds": time.monotonic() - t0, "cap_s": MEASUREMENT_CAP_S, "capped": capped},
        )
    return score_dir(out, smoke=smoke)


def median_rep(reps: list[dict[str, Any]]) -> dict[str, Any]:
    """The rep with the median replay walk (the development screen's rule)."""
    s = sorted(reps, key=lambda r: r["replay_walk_ns"])
    return s[len(s) // 2]


def validate(rows: list[dict[str, Any]], prov: dict[str, Any]) -> list[str]:
    """Frozen VOID checks (README section 4); an empty list is a valid attempt."""
    problems = []
    expected = {(p, a) for p in range(prov["pairs"]) for a in (A, B)}
    seen: dict[tuple[int, str], dict[str, Any]] = {}
    for row in rows:
        key = (row["pair"], row["arm"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} processes")
        return problems
    lanes, admitted = set(), set()
    for (p, a), row in sorted(seen.items()):
        reps = row["reps"]
        if row["rc"] != 0 or row["timed_out"] or reps is None:
            problems.append(f"pair {p} {a}: failed child")
            continue
        if len(reps) != prov["reps"]:
            problems.append(f"pair {p} {a}: {len(reps)} rep lines")
            continue
        for r in reps:
            if r["arm"] != a or r["threads"] != prov["threads"]:
                problems.append(f"pair {p} {a}: rep reports arm {r['arm']} threads {r['threads']}")
            if r["replay_fallback"] or r["check_replay_fallback"] or r["replay_lanes"] == 0:
                problems.append(f"pair {p} {a}: fallback or vacuous replay")
            if not r["replay_lanes"] == r["check_replay_lanes"] == r["record_admitted"]:
                problems.append(
                    f"pair {p} {a}: replay_lanes {r['replay_lanes']}, check_replay_lanes "
                    f"{r['check_replay_lanes']} and record_admitted {r['record_admitted']} differ"
                )
            lanes.add(r["replay_lanes"])
            admitted.add(r["record_admitted"])
        sub = reps[0]["substituted"]
        if a == A and sub != 0:
            problems.append(f"pair {p} open arm substituted {sub}")
        if a == B and sub < MIN_SUBSTITUTED_SHARE * reps[0]["record_admitted"]:
            problems.append(
                f"pair {p} residual substituted {sub} of {reps[0]['record_admitted']} blocks"
            )
    if len(lanes) > 1 or len(admitted) > 1:
        problems.append(f"replay_lanes {sorted(lanes)} or record_admitted {sorted(admitted)} vary")
    return problems


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule (README sections 4 and 5)."""
    problems = validate(rows, prov)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    E = {(row["pair"], row["arm"]): median_rep(row["reps"]) for row in rows}
    temps = {(row["pair"], row["arm"]): row["temp_c_before"] for row in rows}
    pairs = range(prov["pairs"])
    blocks = E[(0, A)]["replay_lanes"]
    diffs = [E[(p, A)]["replay_walk_ns"] - E[(p, B)]["replay_walk_ns"] for p in pairs]
    wall_diffs = [E[(p, A)]["wall_ns"] - E[(p, B)]["wall_ns"] for p in pairs]
    wins = sum(d > 0 for d in diffs)
    g = statistics.median(diffs)
    arms = {}
    for a in (A, B):
        walk = statistics.median(E[(p, a)]["replay_walk_ns"] for p in pairs)
        known = [temps[(p, a)] for p in pairs if temps[(p, a)] is not None]
        arms[a] = {
            "median_walk_ns": walk,
            "walk_per_block_us": walk / blocks / 1e3,
            "median_wall_ns": statistics.median(E[(p, a)]["wall_ns"] for p in pairs),
            "median_edge_copy_ns": statistics.median(
                E[(p, a)]["replay_edge_copy_ns"] for p in pairs
            ),
            "substituted": E[(0, a)]["substituted"],
            "median_temp_c_before": statistics.median(known) if known else None,
        }
    c0 = statistics.median(
        E[(p, A)]["record_construct_admitted_ns"] / E[(p, A)]["record_admitted"] for p in pairs
    )
    replicates = wins >= WINS_NEEDED and g > 0
    summary = {
        "threads": prov["threads"],
        "blocks": blocks,
        "record_admitted": E[(0, A)]["record_admitted"],
        "pairs": prov["pairs"],
        "residual_faster_pairs": wins,
        "diffs_ns": diffs,
        "g_ns": g,
        "g_per_block_us": g / blocks / 1e3,
        "median_wall_diff_ns": statistics.median(wall_diffs),
        "c0_per_block_us": c0 / 1e3,
        "budget_per_block_us": (c0 + g / blocks) / 1e3,
        "arms": arms,
    }
    tag = "SMOKE " if smoke else ""
    verdict = "REPLICATES, BUDGET g" if replicates else "NO BUDGET"
    outcome = (
        f"{tag}VALID {verdict}: residual faster in {wins}/{prov['pairs']} pairs; "
        f"g = {g / 1e6:.2f} ms summed worker ({g / blocks / 1e3:.1f} us per block over "
        f"{blocks} blocks); C0 {c0 / 1e3:.1f} us per block; C0 + g "
        f"{summary['budget_per_block_us']:.1f} us per block"
    )
    return {"outcome": outcome, "problems": [], "summary": summary}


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
