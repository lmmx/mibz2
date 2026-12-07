#!/usr/bin/env python3
"""Frozen i9 replication of the interval-cut emitter consumer screen.

Investigation grothendieckian-synthesis--interval-cut-i9-consumer-replication. Registration:
README.md beside this file (frozen before any i9 data). Recipe: `just bench-interval-cut-i9`
(physical.sh). Diagnostic only: no production change, adoption or release gate.

    python3 physical.py run OUT_DIR [--smoke]
    python3 physical.py score OUT_DIR [--smoke]
"""

from __future__ import annotations

import argparse
import json
import math
import os
import platform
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
HARNESS = ROOT / "research/synthesis/interval-cut-emitter-consumer/harness"
sys.path.insert(0, str(ROOT / "bench"))

import ideal_screen as base  # noqa: E402

RECIPE = "bench-interval-cut-i9"
ARMS = ("open", "residual")
THREADS = 10
PAIRS = 16
REPS = 5
WINS_NEEDED = 12
MIN_LANES = 200
SUBST_SLACK = 2
TIMEOUT_S = 120.0
MEASUREMENT_CAP_S = 900.0
SMOKE_THREADS = 8
SMOKE_PAIRS = 2
SMOKE_REPS = 3

CORPUS_SHA256 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
CORPUS_BYTES = 11_854_933
OUTPUT_SHA256 = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
OUTPUT_BYTES = 209_700_196


class InvalidRun(RuntimeError):
    """A frozen precondition failed: no verdict."""


def params(smoke: bool) -> tuple[int, int, int]:
    return (SMOKE_THREADS, SMOKE_PAIRS, SMOKE_REPS) if smoke else (THREADS, PAIRS, REPS)


def schedule(pairs: int) -> list[list[str]]:
    """Pair i runs A then B when i is even, B then A when i is odd (README section 3)."""
    return [list(ARMS) if i % 2 == 0 else list(reversed(ARMS)) for i in range(pairs)]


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
    """One fresh process with per-child rusage; a timeout kills its process group."""
    with tempfile.TemporaryFile() as out_f, tempfile.TemporaryFile() as err_f:
        t0 = time.monotonic()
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
        elapsed = time.monotonic() - t0
        out_f.seek(0)
        err_f.seek(0)
        return {
            "rc": os.waitstatus_to_exitcode(status),
            "timed_out": timed_out,
            "elapsed_s": elapsed,
            "stdout": out_f.read().decode("utf-8", "replace"),
            "stderr": err_f.read().decode("utf-8", "replace")[-4000:],
            "user_s": ru.ru_utime,
            "sys_s": ru.ru_stime,
            "maxrss_kib": ru.ru_maxrss,
        }


def build(root: Path) -> Path:
    """Build #2616's harness unchanged (`--locked --release`, its own target directory)."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k
        not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR")
    }
    try:
        return base._cargo_build_artifact(
            [
                "cargo",
                "build",
                "--manifest-path",
                str(HARNESS / "Cargo.toml"),
                "--locked",
                "--release",
            ],
            target_name="interval-cut-emitter-consumer",
            target_kind="bin",
            cwd=root,
            env=env,
        )
    except base.InvalidRun as e:
        raise InvalidRun(str(e)) from e


def materialize_corpus(tmp: Path, root: Path) -> Path:
    """The pinned single wikidata.bz2: a verified cache, else the first quarter of wikidata x4."""
    cached = base._find_cached_wikidata_single(root, CORPUS_SHA256)
    if cached is not None:
        return cached
    x4 = base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
    single = tmp / "wikidata.bz2"
    with x4.open("rb") as src:
        single.write_bytes(src.read(CORPUS_BYTES))
    return single


def run(out: Path, *, smoke: bool, root: Path = ROOT) -> int:
    threads, pairs, reps = params(smoke)
    out.mkdir(parents=True, exist_ok=True)
    rows_path = out / "rows.jsonl"
    procs_path = out / "processes.jsonl"
    try:
        exe = build(root)
        with tempfile.TemporaryDirectory(prefix="interval-cut-i9-") as td:
            corpus = materialize_corpus(Path(td), root)
            if base.sha256_file(corpus) != CORPUS_SHA256 or corpus.stat().st_size != CORPUS_BYTES:
                raise InvalidRun("corpus is not the pinned wikidata.bz2")
            ref = base.reference_decompress(corpus)
            if ref["out"] != OUTPUT_BYTES or ref["sha256"] != OUTPUT_SHA256:
                raise InvalidRun(f"reference output {ref} differs from the registration")
            prov = {
                "recipe": RECIPE,
                "smoke": smoke,
                "pin": base.output("git", "rev-parse", "HEAD", cwd=root),
                "registration_sha256": base.sha256_file(HERE / "README.md"),
                "harness_sha256": base.sha256_file(exe),
                "rustc": base.output("rustc", "--version", cwd=root),
                "uname": platform.uname()._asdict(),
                "lscpu": subprocess.run(["lscpu"], capture_output=True, text=True).stdout,
                "corpus_sha256": CORPUS_SHA256,
                "output_sha256": ref["sha256"],
                "output_bytes": ref["out"],
                "threads": threads,
                "pairs": pairs,
                "reps": reps,
                "schedule": schedule(pairs),
            }
            base.save_json(out / "provenance.json", prov)
            spent = 0.0
            with rows_path.open("w") as rows_f, procs_path.open("w") as procs_f:
                for pair, order in enumerate(prov["schedule"]):
                    for position, arm in enumerate(order):
                        temp = package_temp_c()
                        cmd = [str(exe), arm, str(corpus), str(threads), str(reps), OUTPUT_SHA256]
                        r = child(cmd, TIMEOUT_S)
                        spent += r["elapsed_s"]
                        rec = {k: v for k, v in r.items() if k != "stdout"}
                        rec.update(pair=pair, position=position, arm=arm, temp_c=temp)
                        procs_f.write(json.dumps(rec) + "\n")
                        procs_f.flush()
                        print(f"pair {pair} {arm}: rc {r['rc']} {r['elapsed_s']:.2f} s", flush=True)
                        if r["rc"] != 0 or r["timed_out"]:
                            raise InvalidRun(
                                f"pair {pair} {arm}: rc {r['rc']}, timed out {r['timed_out']}: {r['stderr'][-600:]}"
                            )
                        for line in r["stdout"].splitlines():
                            if line.strip():
                                row = json.loads(line)
                                row.update(pair=pair, position=position)
                                rows_f.write(json.dumps(row) + "\n")
                        rows_f.flush()
                        if spent > MEASUREMENT_CAP_S:
                            raise InvalidRun(f"measurement cap exceeded ({spent:.0f} s)")
            prov["measurement_s"] = spent
            base.save_json(out / "provenance.json", prov)
    except (InvalidRun, base.InvalidRun) as e:
        (out / "outcome.txt").write_text(f"INVALID: {e}\n")
        print(f"INVALID: {e}", flush=True)
        return 1
    return score_dir(out, smoke=smoke)


def load(out: Path) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    rows = [json.loads(x) for x in (out / "rows.jsonl").read_text().splitlines() if x.strip()]
    prov = json.loads((out / "provenance.json").read_text())
    return rows, prov


def validate(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> list[str]:
    """README section 4. Returns the failures (empty when valid)."""
    threads, pairs, reps = params(smoke)
    bad: list[str] = []
    if prov.get("corpus_sha256") != CORPUS_SHA256:
        bad.append("corpus SHA-256")
    if prov.get("output_sha256") != OUTPUT_SHA256 or prov.get("output_bytes") != OUTPUT_BYTES:
        bad.append("reference output")
    if prov.get("measurement_s", 0.0) > MEASUREMENT_CAP_S:
        bad.append("measurement cap")
    by: dict[tuple[int, str], list[dict[str, Any]]] = {}
    for r in rows:
        by.setdefault((r["pair"], r["arm"]), []).append(r)
    want = {(p, a) for p in range(pairs) for a in ARMS}
    if set(by) != want:
        bad.append(f"processes {sorted(set(by) ^ want)} missing or unexpected")
    lanes = {r["replay_lanes"] for r in rows}
    if len(lanes) != 1:
        bad.append(f"replay_lanes not constant: {sorted(lanes)}")
    L = min(lanes) if lanes else 0
    if not smoke and L < MIN_LANES:
        bad.append(f"replay_lanes {L} < {MIN_LANES}")
    for key, reps_rows in sorted(by.items()):
        if len(reps_rows) != reps:
            bad.append(f"{key}: {len(reps_rows)} rows, want {reps}")
        for r in reps_rows:
            if r["threads"] != threads:
                bad.append(f"{key}: threads {r['threads']}")
            if r["replay_fallback"] or r["check_replay_fallback"]:
                bad.append(f"{key}: fallback")
            if r["record_admitted"] != L or r["check_replay_lanes"] != L:
                bad.append(f"{key}: record_admitted/check lanes differ from {L}")
            if r["arm"] == "open" and r["substituted"] != 0:
                bad.append(f"{key}: open arm substituted {r['substituted']}")
            if r["arm"] == "residual" and r["substituted"] < L - SUBST_SLACK:
                bad.append(f"{key}: residual substituted {r['substituted']} < {L - SUBST_SLACK}")
    return sorted(set(bad))


def sign_p(wins: int, n: int) -> float:
    """One-sided sign-test p-value P(X >= wins), X ~ Binomial(n, 1/2)."""
    return sum(math.comb(n, k) for k in range(wins, n + 1)) / 2**n


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """README sections 5 and 6."""
    _threads, pairs, _reps = params(smoke)
    bad = validate(rows, prov, smoke=smoke)
    if bad:
        return {"verdict": "INVALID", "failures": bad}
    med: dict[tuple[int, str], dict[str, Any]] = {}
    for p in range(pairs):
        for a in ARMS:
            reps_rows = sorted(
                (r for r in rows if r["pair"] == p and r["arm"] == a),
                key=lambda r: r["replay_walk_ns"],
            )
            med[(p, a)] = reps_rows[len(reps_rows) // 2]
    L = rows[0]["replay_lanes"]
    d = [
        med[(p, "open")]["replay_walk_ns"] - med[(p, "residual")]["replay_walk_ns"]
        for p in range(pairs)
    ]
    wall_d = [med[(p, "open")]["wall_ns"] - med[(p, "residual")]["wall_ns"] for p in range(pairs)]
    g = statistics.median(d)
    wins = sum(x > 0 for x in d)
    holds = wins >= (WINS_NEEDED if not smoke else pairs) and g > 0
    arm = {
        a: {
            "E_median_ms": statistics.median(med[(p, a)]["replay_walk_ns"] for p in range(pairs))
            / 1e6,
            "wall_median_ms": statistics.median(med[(p, a)]["wall_ns"] for p in range(pairs)) / 1e6,
            "edge_copy_median_ms": statistics.median(
                med[(p, a)]["replay_edge_copy_ns"] for p in range(pairs)
            )
            / 1e6,
        }
        for a in ARMS
    }
    for a in ARMS:
        arm[a]["E_per_block_us"] = arm[a]["E_median_ms"] * 1e3 / L
    c0 = statistics.median(
        med[(p, "open")]["record_construct_admitted_ns"] / L for p in range(pairs)
    )
    verdict = (
        ("HOLDS" if holds else "NO BUDGET")
        if not smoke
        else ("SMOKE OK" if not bad else "SMOKE FAIL")
    )
    return {
        "verdict": verdict,
        "pairs": pairs,
        "lanes": L,
        "wins": wins,
        "sign_p": sign_p(wins, pairs),
        "g_ms": g / 1e6,
        "g_per_block_us": g / L / 1e3,
        "diffs_ms": [x / 1e6 for x in d],
        "wall_diff_median_ms": statistics.median(wall_d) / 1e6,
        "arms": arm,
        "C0_per_block_us": c0 / 1e3,
        "builder_budget_per_block_us": (c0 + g / L) / 1e3,
    }


def score_dir(out: Path, *, smoke: bool = False) -> int:
    rows, prov = load(out)
    s = score(rows, prov, smoke=smoke)
    base.save_json(out / "score.json", s)
    if s["verdict"] == "INVALID":
        line = "INVALID: " + "; ".join(s["failures"])
    else:
        line = (
            f"{s['verdict']}: residual faster in {s['wins']}/{s['pairs']} pairs (p {s['sign_p']:.3f}), "
            f"g {s['g_ms']:.2f} ms summed worker walk ({s['g_per_block_us']:.1f} us per block over {s['lanes']}); "
            f"E open {s['arms']['open']['E_median_ms']:.2f} ms, residual {s['arms']['residual']['E_median_ms']:.2f} ms; "
            f"C0 {s['C0_per_block_us']:.0f} us per block; builder budget C0 + g {s['builder_budget_per_block_us']:.0f} us per block"
        )
    (out / "outcome.txt").write_text(line + "\n")
    print(line, flush=True)
    return 0 if s["verdict"] in ("HOLDS", "NO BUDGET", "SMOKE OK") else 1


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("cmd", choices=("run", "score"))
    ap.add_argument("out", type=Path)
    ap.add_argument("--smoke", action="store_true")
    a = ap.parse_args(argv)
    if a.cmd == "run":
        return run(a.out, smoke=a.smoke)
    return score_dir(a.out, smoke=a.smoke)


if __name__ == "__main__":
    sys.exit(main())
