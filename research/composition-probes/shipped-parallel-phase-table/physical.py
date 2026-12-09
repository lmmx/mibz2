#!/usr/bin/env python3
"""Frozen i9 benchmark & scorer for T97: full shipped parallel-decoder phase table on Wikidata.

Investigation: decoder-composition--shipped-parallel-phase-table
Registration:  README.md beside this file, frozen before any timing or execution.
Recipe:        `just bench-shipped-parallel-phase-table` (`physical.sh`).
Standing:      Diagnostic only; zero production `src/` edits, adoption, or release-gate claims.

    python3 physical.py run OUT_DIR [--smoke] [--rounds N] [--threads N]
    python3 physical.py score OUT_DIR
"""

from __future__ import annotations

import argparse
import json
import math
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))

import ideal_screen as base  # noqa: E402

RECIPE = "bench-shipped-parallel-phase-table"
CORPUS_SHA256 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
X1_DECODED_BYTES = 209_700_196
X4_DECODED_BYTES = 838_800_784
BASE_REF_CLOCK_GHZ = 3.7  # i9-10900K nominal TSC/ref-cycles clock

ARMS: tuple[str, ...] = (
    "shipped_open",
    "diag_lazy_base",
    "diag_lazy_2946",
    "diag_lazy_2953",
    "diag_eager_base",
    "diag_eager_2946",
    "diag_eager_2953",
)
SHIPPED_ARM = "shipped_open"
DIAG_COMPARISONS: tuple[tuple[str, str, str], ...] = (
    ("diag_lazy_2946", "diag_lazy_base", "forced LazyCells (#2946 lazy_splice vs base)"),
    ("diag_lazy_2953", "diag_lazy_base", "forced LazyCells (#2953 L3_phase_outer vs base)"),
    ("diag_eager_2946", "diag_eager_base", "forced eager Cells (#2946 splice_geo vs base)"),
    ("diag_eager_2953", "diag_eager_base", "forced eager Cells (#2953 E1_phase_outer vs base)"),
)

DEFAULT_THREADS = 10
DEFAULT_ROUNDS = 8
SMOKE_ROUNDS = 2
SETTLE_S = 0.5
PRESPIN_MS = 100
TIMEOUT_S = 180.0
MEASUREMENT_CAP_S = 1800.0
MIN_ENABLED_PCT = 99.9
MAX_UNATTRIBUTED_RESIDUAL = 0.02
OVERHEAD_WARN_RATIO = 1.05

HW_EVENTS: tuple[str, ...] = (
    "cycles",
    "instructions",
    "ref-cycles",
    "branch-misses",
    "LLC-load-misses",
    "task-clock",
)
SMOKE_EVENTS: tuple[str, ...] = (
    "task-clock",
    "page-faults",
    "context-switches",
)


class InvalidRun(RuntimeError):
    """A frozen precondition failed: nothing is scored as valid."""


def package_temp_c() -> float | None:
    """Return the hottest coretemp Package sensor in degrees C, or None."""
    best = None
    for hw in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (hw / "name").read_text().strip() != "coretemp":
                continue
        except OSError:
            continue
        for lab in hw.glob("temp*_label"):
            try:
                if not lab.read_text().startswith("Package"):
                    continue
                v = int((hw / lab.name.replace("_label", "_input")).read_text()) / 1000.0
            except (OSError, ValueError):
                continue
            best = v if best is None else max(best, v)
    return best


def cpu_model_name() -> str:
    """Return the host CPU model name from /proc/cpuinfo or platform."""
    try:
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.lower().startswith("model name"):
                return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return platform.processor() or "unknown"


def find_or_materialize_corpus(tmp: Path, *, x4: bool) -> tuple[Path, int]:
    """Return SHA-256 verified Wikidata x4 (or x1 for smoke) corpus path and expected decoded bytes."""
    env_override = os.environ.get("T97_WIKIDATA_PATH")
    wiki: Path | None = None
    if env_override:
        p = Path(env_override)
        if p.is_file() and base.sha256_file(p) == CORPUS_SHA256:
            wiki = p
    if wiki is None:
        wiki = base._find_cached_wikidata_single(ROOT, CORPUS_SHA256)
    if wiki is None:
        tmp_fallback = Path("/tmp/t97-wiki/wikidata.bz2")
        if tmp_fallback.is_file() and base.sha256_file(tmp_fallback) == CORPUS_SHA256:
            wiki = tmp_fallback
    if not x4:
        if wiki is None:
            base.materialize_wikidata_x4(tmp, root=ROOT, verify_x4_sha=False)
            wiki = tmp / "wikidata-single.bz2"
        if not wiki.is_file() or base.sha256_file(wiki) != CORPUS_SHA256:
            raise InvalidRun(f"no Wikidata x1 corpus with SHA-256 {CORPUS_SHA256}")
        return wiki, X1_DECODED_BYTES

    if wiki is not None:
        x4_path = tmp / "wikidata-x4.bz2"
        raw = wiki.read_bytes()
        with x4_path.open("wb") as f:
            for _ in range(4):
                f.write(raw)
        return x4_path, X4_DECODED_BYTES

    x4_path = base.materialize_wikidata_x4(tmp, root=ROOT, verify_x4_sha=True)
    return x4_path, X4_DECODED_BYTES


def build_binaries(root: Path) -> tuple[Path, Path, dict[str, Any]]:
    """Build uninstrumented and profiled harness binaries in separate target dirs under `target/`."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    manifest = str(HERE / "harness/Cargo.toml")
    uninst_dir = root / "target/t97-uninst"
    profile_dir = root / "target/t97-profile"

    uninst_exe = base._cargo_build_artifact(
        [
            "cargo",
            "build",
            "--manifest-path",
            manifest,
            "--locked",
            "--release",
            "--target-dir",
            str(uninst_dir),
            "--bin",
            "t97-harness",
        ],
        target_name="t97-harness",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    profile_exe = base._cargo_build_artifact(
        [
            "cargo",
            "build",
            "--manifest-path",
            manifest,
            "--locked",
            "--release",
            "--features",
            "profile",
            "--target-dir",
            str(profile_dir),
            "--bin",
            "t97-harness",
        ],
        target_name="t97-harness",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    info = {
        "uninst_exe": str(uninst_exe),
        "uninst_sha256": base.sha256_file(uninst_exe),
        "profile_exe": str(profile_exe),
        "profile_sha256": base.sha256_file(profile_exe),
        "build_rs_sha256": base.sha256_file(HERE / "harness/build.rs"),
        "main_rs_sha256": base.sha256_file(HERE / "harness/src/main.rs"),
        "kernels_rs_sha256": base.sha256_file(HERE / "harness/src/kernels.rs"),
        "metrics_rs_sha256": base.sha256_file(HERE / "harness/src/metrics.rs"),
    }
    return uninst_exe, profile_exe, info


def parse_perf_csv(csv_path: Path) -> dict[str, dict[str, Any]]:
    """Parse `perf stat -x,` output into `{event: {value, enabled_pct}}`."""
    out: dict[str, dict[str, Any]] = {}
    if not csv_path.is_file():
        return out
    for raw in csv_path.read_text(encoding="utf-8", errors="replace").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(",")
        if len(parts) < 3:
            continue
        val_s = parts[0].strip()
        ev = parts[2].strip()
        # Strip perf modifiers (e.g. `:u` or `/.../`) cleanly while keeping base name
        ev_key = ev.split(":")[0]
        if val_s in ("<not supported>", "<not counted>", ""):
            val = None
        else:
            try:
                val = float(val_s)
            except ValueError:
                val = None
        enabled_pct = 100.0
        if len(parts) >= 5 and parts[4].strip():
            try:
                enabled_pct = float(parts[4].strip())
            except ValueError:
                enabled_pct = 100.0
        out[ev_key] = {"value": val, "enabled_pct": enabled_pct}
    return out


def probe_perf(events: tuple[str, ...]) -> bool:
    """Return True if `perf stat` can read at least one event on this host."""
    if shutil.which("perf") is None:
        return False
    with tempfile.TemporaryDirectory() as td:
        csv = Path(td) / "probe.csv"
        cmd = ["perf", "stat", "-x,", "-o", str(csv), "-e", ",".join(events), "--", "true"]
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode != 0:
            return False
        parsed = parse_perf_csv(csv)
        return any(v.get("value") is not None for v in parsed.values())


def run_once(
    exe: Path,
    arm: str,
    corpus: Path,
    threads: int,
    prespin_ms: int,
    expected_bytes: int | None,
    expected_hash: str | None,
    verify_sha256: bool,
    events: tuple[str, ...] | None,
    tmp: Path,
) -> dict[str, Any]:
    """Execute one harness run (optionally under perf stat) and return its JSON record."""
    cmd = [
        str(exe),
        "--arm",
        arm,
        "--input",
        str(corpus),
        "--threads",
        str(threads),
        "--prespin-ms",
        str(prespin_ms),
    ]
    if expected_bytes is not None:
        cmd += ["--expected-bytes", str(expected_bytes)]
    if expected_hash is not None:
        cmd += ["--expected-hash", expected_hash]
    if verify_sha256:
        cmd.append("--verify-sha256")

    perf_csv = tmp / "perf.csv"
    if perf_csv.exists():
        perf_csv.unlink()
    full_cmd = (
        ["perf", "stat", "-x,", "-o", str(perf_csv), "-e", ",".join(events), "--", *cmd]
        if events
        else cmd
    )
    t_start = time.monotonic()
    res = subprocess.run(full_cmd, capture_output=True, text=True, timeout=TIMEOUT_S)
    elapsed_s = time.monotonic() - t_start
    if res.returncode != 0:
        raise InvalidRun(
            f"arm={arm} failed (rc={res.returncode}): stdout={res.stdout[-500:]} stderr={res.stderr[-500:]}"
        )
    lines = [ln for ln in res.stdout.splitlines() if ln.strip()]
    if not lines:
        raise InvalidRun(f"arm={arm} produced no JSON output")
    rec = json.loads(lines[-1])
    rec["perf"] = parse_perf_csv(perf_csv) if events else {}
    rec["host_elapsed_s"] = elapsed_s
    rec["temp_c"] = package_temp_c()
    return rec


def schedule_round(round_idx: int) -> list[tuple[str, str]]:
    """Rotated and reversed arm order; paired (uninst, profile) order alternated per round."""
    n = len(ARMS)
    rot = [ARMS[(i + round_idx) % n] for i in range(n)]
    if round_idx % 2 == 1:
        rot.reverse()
    modes = ("uninst", "profile") if round_idx % 2 == 0 else ("profile", "uninst")
    cells: list[tuple[str, str]] = []
    for arm in rot:
        for mode in modes:
            cells.append((arm, mode))
    return cells


def run_experiment(out_dir: Path, *, smoke: bool, rounds: int, threads: int) -> None:
    """Build binaries, verify 14/14 SHA-256 parity, execute paired rounds, and score."""
    out_dir.mkdir(parents=True, exist_ok=True)
    x4 = not smoke
    events = SMOKE_EVENTS if smoke else HW_EVENTS
    perf_ok = probe_perf(events)
    if not smoke and not perf_ok:
        raise InvalidRun("hardware perf stat probe failed on non-smoke run")

    uninst_exe, profile_exe, build_info = build_binaries(ROOT)

    with tempfile.TemporaryDirectory(prefix="t97-corpus-") as td:
        tmp = Path(td)
        corpus, expected_bytes = find_or_materialize_corpus(tmp, x4=x4)
        print(
            f"T97 run starting: smoke={smoke} x4={x4} threads={threads} rounds={rounds} "
            f"perf_ok={perf_ok} corpus={corpus} ({corpus.stat().st_size} B -> {expected_bytes} B)"
        )

        # 1. Untimed byte-exact SHA-256 parity check across all 7 arms (both binaries on shipped_open
        #    and all diagnostic arms on uninst + profile).
        ref_rec = run_once(
            uninst_exe,
            SHIPPED_ARM,
            corpus,
            threads,
            0,
            expected_bytes,
            None,
            True,
            None,
            tmp,
        )
        ref_hash64 = ref_rec["hash64"]
        ref_sha256 = ref_rec["sha256"]
        assert ref_sha256 is not None
        parity_checks: list[dict[str, Any]] = [
            {
                "arm": SHIPPED_ARM,
                "mode": "uninst",
                "decoded_bytes": ref_rec["decoded_bytes"],
                "hash64": ref_hash64,
                "sha256": ref_sha256,
                "resolved_workers": ref_rec["resolved_workers"],
                "resolved_window": ref_rec["resolved_window"],
            }
        ]
        for arm in ARMS:
            for mode, exe in (("uninst", uninst_exe), ("profile", profile_exe)):
                if arm == SHIPPED_ARM and mode == "uninst":
                    continue
                chk = run_once(
                    exe,
                    arm,
                    corpus,
                    threads,
                    0,
                    expected_bytes,
                    ref_hash64,
                    True,
                    None,
                    tmp,
                )
                if chk["sha256"] != ref_sha256:
                    raise InvalidRun(
                        f"SHA-256 parity mismatch on {arm}/{mode}: got {chk['sha256']} != {ref_sha256}"
                    )
                parity_checks.append(
                    {
                        "arm": arm,
                        "mode": mode,
                        "decoded_bytes": chk["decoded_bytes"],
                        "hash64": chk["hash64"],
                        "sha256": chk["sha256"],
                        "resolved_workers": chk["resolved_workers"],
                        "resolved_window": chk["resolved_window"],
                    }
                )
        print(
            f"Parity verified: 14/14 (arm, mode) pairs matched SHA-256 {ref_sha256[:16]}... "
            f"({expected_bytes} B; shipped_open resolved {ref_rec['resolved_workers']} workers, "
            f"window {ref_rec['resolved_window']})"
        )

        # Write manifest before timed measurement.
        git_head = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip()
        manifest = {
            "recipe": RECIPE,
            "git_head": git_head,
            "smoke": smoke,
            "workload": "wikidata_x1" if smoke else "wikidata_x4",
            "corpus_single_sha256": CORPUS_SHA256,
            "expected_decoded_bytes": expected_bytes,
            "expected_hash64": ref_hash64,
            "expected_sha256": ref_sha256,
            "requested_threads": threads,
            "rounds": rounds,
            "settle_s": 0.0 if smoke else SETTLE_S,
            "prespin_ms": 0 if smoke else PRESPIN_MS,
            "perf_ok": perf_ok,
            "events": list(events) if perf_ok else [],
            "host": {
                "hostname": platform.node(),
                "kernel": platform.release(),
                "cpu_model": cpu_model_name(),
                "cpus_online": os.cpu_count(),
                "cpus_allowed": sorted(os.sched_getaffinity(0))
                if hasattr(os, "sched_getaffinity")
                else [],
            },
            "build": build_info,
            "parity_checks": parity_checks,
        }
        (out_dir / "manifest.json").write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )

        # 2. Warmup (discarded; page cache + allocator + turbo stabilization).
        for warm_arm in (SHIPPED_ARM, "diag_lazy_base", "diag_eager_base"):
            run_once(
                uninst_exe,
                warm_arm,
                corpus,
                threads,
                0 if smoke else PRESPIN_MS,
                expected_bytes,
                ref_hash64,
                False,
                None,
                tmp,
            )

        # 3. Measured paired rounds.
        samples_path = out_dir / "samples.jsonl"
        t_meas0 = time.monotonic()
        settle = 0.0 if smoke else SETTLE_S
        prespin = 0 if smoke else PRESPIN_MS
        active_events = events if perf_ok else None

        with samples_path.open("w", encoding="utf-8") as sf:
            for r_idx in range(rounds):
                for pos, (arm, mode) in enumerate(schedule_round(r_idx)):
                    elapsed = time.monotonic() - t_meas0
                    if elapsed > MEASUREMENT_CAP_S:
                        raise InvalidRun(
                            f"measurement exceeded cap {MEASUREMENT_CAP_S}s at round {r_idx} {arm}/{mode}"
                        )
                    if settle > 0.0:
                        time.sleep(settle)
                    exe = uninst_exe if mode == "uninst" else profile_exe
                    rec = run_once(
                        exe,
                        arm,
                        corpus,
                        threads,
                        prespin,
                        expected_bytes,
                        ref_hash64,
                        False,
                        active_events,
                        tmp,
                    )
                    rec["round"] = r_idx
                    rec["position"] = pos
                    rec["mode"] = mode
                    sf.write(json.dumps(rec, sort_keys=True) + "\n")
                    sf.flush()
                print(
                    f"Completed round {r_idx + 1}/{rounds} "
                    f"(elapsed {time.monotonic() - t_meas0:.1f}s)"
                )

    score_experiment(out_dir)


def paired_ratio_stats(
    num_by_round: dict[int, float], den_by_round: dict[int, float]
) -> dict[str, Any]:
    """Compute paired per-round ratio median, 95% log-t CI, and min/max."""
    common = sorted(set(num_by_round) & set(den_by_round))
    ratios = [num_by_round[r] / den_by_round[r] for r in common if den_by_round[r] > 0]
    if not ratios:
        return {"n": 0, "median": None, "ci_lo": None, "ci_hi": None, "min": None, "max": None}
    sr = sorted(ratios)
    med = statistics.median(sr)
    # Normal-approx log-ratio 95% CI across paired rounds (t-crit for small df)
    n = len(sr)
    if n >= 2:
        logs = [math.log(x) for x in sr]
        mean_l = statistics.mean(logs)
        sd_l = statistics.stdev(logs)
        # Conservative Student-t 97.5% quantile table for df = 1..20
        t_table = {
            1: 12.706,
            2: 4.303,
            3: 3.182,
            4: 2.776,
            5: 2.571,
            6: 2.447,
            7: 2.365,
            8: 2.306,
            9: 2.262,
            10: 2.228,
            11: 2.201,
            12: 2.179,
            13: 2.160,
            14: 2.145,
            15: 2.131,
        }
        t_crit = t_table.get(n - 1, 2.093)
        half = t_crit * sd_l / math.sqrt(n)
        ci_lo = math.exp(mean_l - half)
        ci_hi = math.exp(mean_l + half)
    else:
        ci_lo = med
        ci_hi = med
    return {
        "n": n,
        "median": med,
        "ci_lo": ci_lo,
        "ci_hi": ci_hi,
        "min": sr[0],
        "max": sr[-1],
    }


def med_or_zero(vals: list[float]) -> float:
    """Return median of `vals`, or 0.0 when empty."""
    return statistics.median(vals) if vals else 0.0


def score_experiment(out_dir: Path) -> dict[str, Any]:
    """Deterministically score a T97 run directory against the frozen rules."""
    manifest = json.loads((out_dir / "manifest.json").read_text(encoding="utf-8"))
    samples = [
        json.loads(line)
        for line in (out_dir / "samples.jsonl").read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    smoke = bool(manifest["smoke"])
    exp_bytes = int(manifest["expected_decoded_bytes"])
    exp_hash = manifest["expected_hash64"]
    rounds = int(manifest["rounds"])

    validity_errors: list[str] = []
    warnings: list[str] = []

    by_arm_mode: dict[tuple[str, str], list[dict[str, Any]]] = {}
    for s in samples:
        if s["decoded_bytes"] != exp_bytes or s["hash64"] != exp_hash:
            validity_errors.append(f"parity mismatch in round {s['round']} {s['arm']}/{s['mode']}")
        if not smoke:
            for ev, ev_data in s.get("perf", {}).items():
                if ev_data.get("value") is None:
                    validity_errors.append(
                        f"missing perf counter {ev} in round {s['round']} {s['arm']}/{s['mode']}"
                    )
                elif ev_data.get("enabled_pct", 0.0) < MIN_ENABLED_PCT:
                    validity_errors.append(
                        f"multiplexed perf counter {ev} ({ev_data.get('enabled_pct')}%) "
                        f"in round {s['round']} {s['arm']}/{s['mode']}"
                    )
        by_arm_mode.setdefault((s["arm"], s["mode"]), []).append(s)

    for arm in ARMS:
        for mode in ("uninst", "profile"):
            got = len(by_arm_mode.get((arm, mode), []))
            if got != rounds:
                validity_errors.append(f"expected {rounds} samples for {arm}/{mode}, got {got}")

    # Check shipped_open resolved worker config on i9 (non-smoke).
    shipped_uninst = by_arm_mode.get((SHIPPED_ARM, "uninst"), [])
    shipped_workers = sorted({s["resolved_workers"] for s in shipped_uninst})
    shipped_windows = sorted({s["resolved_window"] for s in shipped_uninst})
    if len(shipped_workers) != 1 or len(shipped_windows) != 1:
        validity_errors.append(
            f"inconsistent shipped_open worker config across rounds: workers={shipped_workers}, windows={shipped_windows}"
        )
    is_i9 = "10900K" in manifest.get("host", {}).get("cpu_model", "")
    if not smoke and is_i9 and (shipped_workers != [8] or shipped_windows != [32]):
        validity_errors.append(
            f"shipped_open on unpinned 10T i9 expected workers=[8], window=[32], "
            f"got workers={shipped_workers}, window={shipped_windows}"
        )

    arm_summaries: dict[str, dict[str, Any]] = {}
    for arm in ARMS:
        us = by_arm_mode.get((arm, "uninst"), [])
        ps = by_arm_mode.get((arm, "profile"), [])

        u_wall_ms = [s["wall_ns"] / 1e6 for s in us]
        p_wall_ms = [s["wall_ns"] / 1e6 for s in ps]
        med_u_wall_ms = med_or_zero(u_wall_ms)
        med_p_wall_ms = med_or_zero(p_wall_ms)

        overhead = paired_ratio_stats(
            {s["round"]: float(s["wall_ns"]) for s in ps},
            {s["round"]: float(s["wall_ns"]) for s in us},
        )
        if (
            arm == SHIPPED_ARM
            and overhead["median"] is not None
            and overhead["median"] > OVERHEAD_WARN_RATIO
        ):
            warnings.append(
                f"OVERHEAD-WARN: shipped_open profile/uninst median wall ratio {overhead['median']:.4f} > {OVERHEAD_WARN_RATIO}"
            )

        # Hardware perf stats on uninst samples (cycles, instructions, ref-cycles, LLC-load-misses)
        eff_clocks_ghz = []
        hw_cyc_per_b = []
        hw_ir_per_b = []
        hw_ipc = []
        hw_llc_miss_per_b = []
        for s in us:
            pf = s.get("perf", {})
            cyc = pf.get("cycles", {}).get("value")
            ins = pf.get("instructions", {}).get("value")
            refc = pf.get("ref-cycles", {}).get("value")
            llcm = pf.get("LLC-load-misses", {}).get("value")
            if cyc and refc:
                eff_clocks_ghz.append(BASE_REF_CLOCK_GHZ * cyc / refc)
            if cyc:
                hw_cyc_per_b.append(cyc / exp_bytes)
            if ins:
                hw_ir_per_b.append(ins / exp_bytes)
            if cyc and ins:
                hw_ipc.append(ins / cyc)
            if llcm is not None:
                hw_llc_miss_per_b.append(llcm / exp_bytes)

        eff_ghz = statistics.median(eff_clocks_ghz) if eff_clocks_ghz else None

        # Aggregate profiled phase metrics (medians across rounds)
        prof_list = [s["profile"] for s in ps if s.get("profile")]

        def pmed(key: str) -> float:
            return med_or_zero([float(p[key]) for p in prof_list])

        w_obs = int(med_or_zero([float(p["worker_threads_observed"]) for p in prof_list]))
        wall_tr_ns = pmed("wall_trace_ns")

        phase_ns = {
            "scan_huffman": pmed("scan_huffman_ns"),
            "scan_send": pmed("scan_send_ns"),
            "scan_wait_slot": pmed("scan_wait_slot_ns"),
            "scan_wait_input": pmed("scan_wait_input_ns"),
            "worker_run_formation": pmed("worker_run_formation_ns"),
            "worker_slot_prep": pmed("worker_slot_prep_ns"),
            "worker_induction": pmed("worker_induction_ns"),
            "worker_wire": pmed("worker_wire_ns"),
            "worker_emission": pmed("worker_emission_ns"),
            "worker_rle1_crc": pmed("worker_rle1_crc_ns"),
            "worker_failed_attempt": pmed("worker_failed_attempt_ns"),
            "worker_fallback_invert": pmed("worker_fallback_invert_ns"),
            "worker_ready_publish": pmed("worker_ready_publish_ns"),
            "worker_invert_total": pmed("worker_invert_total_ns"),
            "worker_wait_job": pmed("worker_wait_job_ns"),
            "worker_starve_before_last_issue": pmed("worker_starve_before_last_issue_ns"),
            "worker_starve_while_scanner_scanning": pmed("worker_starve_while_scanner_scanning_ns"),
            "worker_starve_while_scanner_waiting": pmed("worker_starve_while_scanner_waiting_ns"),
            "worker_sched_wait": pmed("worker_sched_wait_ns"),
            "reader_wait": pmed("reader_wait_ns"),
            "reader_consume": pmed("reader_consume_ns"),
        }

        inner_sum = (
            phase_ns["worker_slot_prep"]
            + phase_ns["worker_induction"]
            + phase_ns["worker_wire"]
            + phase_ns["worker_emission"]
            + phase_ns["worker_failed_attempt"]
            + phase_ns["worker_fallback_invert"]
        )
        inv_tot = phase_ns["worker_invert_total"]
        residual_frac = abs(inv_tot - inner_sum) / inv_tot if inv_tot > 0 else 0.0
        if residual_frac > MAX_UNATTRIBUTED_RESIDUAL:
            validity_errors.append(
                f"{arm}: unattributed invert residual {residual_frac:.4f} > {MAX_UNATTRIBUTED_RESIDUAL}"
            )

        worker_other_ns = max(0.0, inv_tot - inner_sum) + phase_ns["worker_ready_publish"]
        phase_ns["worker_other"] = worker_other_ns
        phase_ns["worker_emission_with_wire"] = (
            phase_ns["worker_wire"] + phase_ns["worker_emission"]
        )
        worker_busy_total_ns = (
            phase_ns["worker_run_formation"]
            + phase_ns["worker_slot_prep"]
            + phase_ns["worker_induction"]
            + phase_ns["worker_wire"]
            + phase_ns["worker_emission"]
            + phase_ns["worker_rle1_crc"]
            + phase_ns["worker_failed_attempt"]
            + phase_ns["worker_fallback_invert"]
            + worker_other_ns
        )

        # Normalize phases to core-ms, ns/B, and effective-clock cyc/B
        phases_norm: dict[str, dict[str, Any]] = {}
        for k, ns in phase_ns.items():
            ns_per_b = ns / exp_bytes if exp_bytes > 0 else 0.0
            cyc_per_b = ns_per_b * eff_ghz if eff_ghz is not None else None
            phases_norm[k] = {
                "core_ms": ns / 1e6,
                "ns_per_byte": ns_per_b,
                "eff_cyc_per_byte": cyc_per_b,
                "pct_of_worker_busy": (100.0 * ns / worker_busy_total_ns)
                if worker_busy_total_ns > 0
                else 0.0,
            }

        scan_busy_ns = phase_ns["scan_huffman"] + phase_ns["scan_send"]
        scan_busy_share = scan_busy_ns / wall_tr_ns if wall_tr_ns > 0 else 0.0

        # Active worker histogram median per bucket
        hist_len = max((len(p.get("active_workers_hist", [])) for p in prof_list), default=0)
        hist_med = [
            med_or_zero(
                [
                    float(p["active_workers_hist"][k])
                    for p in prof_list
                    if len(p.get("active_workers_hist", [])) > k
                ]
            )
            for k in range(hist_len)
        ]

        # Per-route aggregation (medians across rounds)
        route_names = sorted({rn for p in prof_list for rn in p.get("routes", {}).keys()})
        routes_summary: dict[str, dict[str, Any]] = {}
        for rn in route_names:
            r_list = [p["routes"][rn] for p in prof_list if rn in p.get("routes", {})]
            blocks = int(round(med_or_zero([float(r["blocks"]) for r in r_list])))
            dec_b = int(round(med_or_zero([float(r["decoded_bytes"]) for r in r_list])))
            failed_ns = med_or_zero([float(r["failed_attempt_ns"]) for r in r_list])
            fb_ns = med_or_zero([float(r["fallback_invert_ns"]) for r in r_list])
            routes_summary[rn] = {
                "blocks": blocks,
                "decoded_bytes": dec_b,
                "byte_share_pct": (100.0 * dec_b / exp_bytes) if exp_bytes > 0 else 0.0,
                "slot_prep_ms": med_or_zero([float(r["slot_prep_ns"]) for r in r_list]) / 1e6,
                "induction_ms": med_or_zero([float(r["induction_ns"]) for r in r_list]) / 1e6,
                "wire_ms": med_or_zero([float(r["wire_ns"]) for r in r_list]) / 1e6,
                "emission_ms": med_or_zero([float(r["emission_ns"]) for r in r_list]) / 1e6,
                "failed_attempt_ms": failed_ns / 1e6,
                "failed_attempt_ns_per_byte": failed_ns / exp_bytes if exp_bytes > 0 else 0.0,
                "fallback_invert_ms": fb_ns / 1e6,
            }

        arm_summaries[arm] = {
            "standing": "shipped" if arm == SHIPPED_ARM else "diagnostic_forced_kernel",
            "resolved_workers": us[0]["resolved_workers"] if us else 0,
            "resolved_window": us[0]["resolved_window"] if us else 0,
            "worker_threads_observed": w_obs,
            "uninst_wall_ms": med_u_wall_ms,
            "uninst_gb_per_s": (exp_bytes / (med_u_wall_ms * 1e6)) if med_u_wall_ms > 0 else 0.0,
            "uninst_ns_per_byte": (med_u_wall_ms * 1e6 / exp_bytes) if exp_bytes > 0 else 0.0,
            "profile_wall_ms": med_p_wall_ms,
            "profile_over_uninst": overhead,
            "rss_mib_median": med_or_zero([float(s["rss_kb"]) for s in us]) / 1024.0,
            "hw_perf": {
                "eff_clock_ghz": eff_ghz,
                "cycles_per_byte": statistics.median(hw_cyc_per_b) if hw_cyc_per_b else None,
                "instructions_per_byte": statistics.median(hw_ir_per_b) if hw_ir_per_b else None,
                "ipc": statistics.median(hw_ipc) if hw_ipc else None,
                "llc_load_misses_per_byte": statistics.median(hw_llc_miss_per_b)
                if hw_llc_miss_per_b
                else None,
            },
            "worker_busy_total_ms": worker_busy_total_ns / 1e6,
            "invert_residual_frac": residual_frac,
            "scan_busy_share": scan_busy_share,
            "first_issue_ms": pmed("first_issue_ns") / 1e6,
            "last_issue_ms": pmed("last_issue_ns") / 1e6,
            "tail_after_last_issue_ms": pmed("tail_after_last_issue_ns") / 1e6,
            "active_workers_mean": pmed("active_workers_mean"),
            "active_workers_hist": hist_med,
            "median_issue_to_take_ms": pmed("median_issue_to_take_ns") / 1e6,
            "median_take_to_ready_ms": pmed("median_take_to_ready_ns") / 1e6,
            "median_ready_to_read_ms": pmed("median_ready_to_read_ns") / 1e6,
            "matched_blocks": int(round(pmed("matched_blocks"))),
            "unmatched_blocks": int(round(pmed("unmatched_blocks"))),
            "phases": phases_norm,
            "routes": routes_summary,
        }

    # Bottleneck classification on shipped_open
    sh = arm_summaries[SHIPPED_ARM]
    wall_ms = sh["profile_wall_ms"] or sh["uninst_wall_ms"]
    w_cnt = max(sh["worker_threads_observed"], 1)
    scan_busy_share = sh["scan_busy_share"]
    scan_wait_slot_share = (
        sh["phases"]["scan_wait_slot"]["core_ms"] / wall_ms if wall_ms > 0 else 0.0
    )
    starve_scan_share = (
        sh["phases"]["worker_starve_while_scanner_scanning"]["core_ms"] / (w_cnt * wall_ms)
        if wall_ms > 0
        else 0.0
    )
    reader_wait_share = sh["phases"]["reader_wait"]["core_ms"] / wall_ms if wall_ms > 0 else 0.0
    reader_consume_share = (
        sh["phases"]["reader_consume"]["core_ms"] / wall_ms if wall_ms > 0 else 0.0
    )

    if scan_busy_share >= 0.85 and scan_wait_slot_share <= 0.05 and starve_scan_share >= 0.10:
        limiting_stage = "SCANNER-BOUND"
    elif (
        scan_wait_slot_share >= 0.10
        and sh["active_workers_mean"] >= 0.85 * w_cnt
        and reader_wait_share >= 0.50
    ):
        limiting_stage = "WORKER-BOUND"
    elif (
        reader_consume_share >= 0.80 and reader_wait_share <= 0.10 and scan_wait_slot_share >= 0.10
    ):
        limiting_stage = "READER-BOUND"
    else:
        limiting_stage = "MIXED"

    # Largest worker phase on shipped_open
    worker_phase_keys = (
        "worker_run_formation",
        "worker_slot_prep",
        "worker_induction",
        "worker_wire",
        "worker_emission",
        "worker_rle1_crc",
        "worker_failed_attempt",
        "worker_fallback_invert",
    )
    largest_worker_phase = max(
        worker_phase_keys,
        key=lambda k: sh["phases"][k]["ns_per_byte"],
    )
    if limiting_stage == "SCANNER-BOUND":
        most_promising_op = (
            f"serial Huffman scanning (`scan_huffman`, {sh['phases']['scan_huffman']['ns_per_byte']:.4f} ns/B, "
            f"scanner busy {100.0 * scan_busy_share:.1f}% of wall; largest worker phase is "
            f"`{largest_worker_phase}` at {sh['phases'][largest_worker_phase]['ns_per_byte']:.4f} ns/B)"
        )
    elif limiting_stage == "WORKER-BOUND":
        most_promising_op = (
            f"worker `{largest_worker_phase}` ({sh['phases'][largest_worker_phase]['ns_per_byte']:.4f} ns/B, "
            f"{sh['phases'][largest_worker_phase]['pct_of_worker_busy']:.1f}% of worker busy work)"
        )
    elif limiting_stage == "READER-BOUND":
        most_promising_op = f"reader delivery/consumption (`reader_consume`, {sh['phases']['reader_consume']['ns_per_byte']:.4f} ns/B)"
    else:
        most_promising_op = (
            f"mixed bottleneck (scanner busy {100.0 * scan_busy_share:.1f}%, active workers "
            f"{sh['active_workers_mean']:.2f}/{w_cnt}; largest worker phase `{largest_worker_phase}` "
            f"at {sh['phases'][largest_worker_phase]['ns_per_byte']:.4f} ns/B)"
        )

    # Diagnostic candidate comparisons (strictly within routes they change)
    diag_results: dict[str, dict[str, Any]] = {}
    for cand, ctrl, desc in DIAG_COMPARISONS:
        u_cand = {s["round"]: float(s["wall_ns"]) for s in by_arm_mode.get((cand, "uninst"), [])}
        u_ctrl = {s["round"]: float(s["wall_ns"]) for s in by_arm_mode.get((ctrl, "uninst"), [])}
        wall_ratio = paired_ratio_stats(u_cand, u_ctrl)

        p_cand_ind = {
            s["round"]: float(s["profile"]["worker_induction_ns"])
            for s in by_arm_mode.get((cand, "profile"), [])
            if s.get("profile")
        }
        p_ctrl_ind = {
            s["round"]: float(s["profile"]["worker_induction_ns"])
            for s in by_arm_mode.get((ctrl, "profile"), [])
            if s.get("profile")
        }
        ind_ratio = paired_ratio_stats(p_cand_ind, p_ctrl_ind)

        c_cand = {
            s["round"]: float(s["perf"]["cycles"]["value"])
            for s in by_arm_mode.get((cand, "uninst"), [])
            if s.get("perf", {}).get("cycles", {}).get("value")
        }
        c_ctrl = {
            s["round"]: float(s["perf"]["cycles"]["value"])
            for s in by_arm_mode.get((ctrl, "uninst"), [])
            if s.get("perf", {}).get("cycles", {}).get("value")
        }
        cyc_ratio = paired_ratio_stats(c_cand, c_ctrl)

        verdict = "UNRESOLVED / FLAT"
        if wall_ratio["ci_hi"] is not None and wall_ratio["ci_hi"] < 0.99:
            verdict = "FASTER"
        elif wall_ratio["ci_lo"] is not None and wall_ratio["ci_lo"] > 1.01:
            verdict = "SLOWER"

        diag_results[cand] = {
            "standing": "DIAGNOSTIC (forced-kernel; not shipped)",
            "baseline": ctrl,
            "description": desc,
            "verdict": verdict,
            "uninst_wall_ratio": wall_ratio,
            "induction_ns_ratio": ind_ratio,
            "whole_cycles_ratio": cyc_ratio,
        }

    status = "VALID" if not validity_errors else "INVALID"
    summary = {
        "recipe": RECIPE,
        "status": status,
        "smoke": smoke,
        "validity_errors": validity_errors,
        "warnings": warnings,
        "limiting_stage": limiting_stage,
        "largest_worker_phase": largest_worker_phase,
        "most_promising_operation": most_promising_op,
        "arms": arm_summaries,
        "diagnostic_comparisons": diag_results,
    }
    (out_dir / "summary.json").write_text(
        json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )

    # Write phase_table.tsv
    tsv_cols = [
        "arm",
        "standing",
        "uninst_wall_ms",
        "uninst_gb_s",
        "profile_over_uninst",
        "eff_ghz",
        "hw_cyc_b",
        "hw_ir_b",
        "scan_huff_ns_b",
        "scan_wait_slot_ms",
        "scan_busy_pct",
        "run_form_ns_b",
        "slot_prep_ns_b",
        "induce_ns_b",
        "wire_ns_b",
        "emit_walk_ns_b",
        "rle1_crc_ns_b",
        "failed_ns_b",
        "fallback_ns_b",
        "other_ns_b",
        "worker_wait_ms",
        "active_workers_mean",
        "reader_wait_ms",
        "reader_consume_ms",
    ]
    tsv_lines = ["\t".join(tsv_cols)]
    for arm in ARMS:
        a = arm_summaries[arm]
        ph = a["phases"]
        hw = a["hw_perf"]
        ov = a["profile_over_uninst"]["median"]
        tsv_lines.append(
            "\t".join(
                [
                    arm,
                    a["standing"],
                    f"{a['uninst_wall_ms']:.3f}",
                    f"{a['uninst_gb_per_s']:.3f}",
                    f"{ov:.4f}" if ov is not None else "na",
                    f"{hw['eff_clock_ghz']:.3f}" if hw["eff_clock_ghz"] is not None else "na",
                    f"{hw['cycles_per_byte']:.4f}" if hw["cycles_per_byte"] is not None else "na",
                    f"{hw['instructions_per_byte']:.4f}"
                    if hw["instructions_per_byte"] is not None
                    else "na",
                    f"{ph['scan_huffman']['ns_per_byte']:.5f}",
                    f"{ph['scan_wait_slot']['core_ms']:.3f}",
                    f"{100.0 * a['scan_busy_share']:.2f}",
                    f"{ph['worker_run_formation']['ns_per_byte']:.5f}",
                    f"{ph['worker_slot_prep']['ns_per_byte']:.5f}",
                    f"{ph['worker_induction']['ns_per_byte']:.5f}",
                    f"{ph['worker_wire']['ns_per_byte']:.5f}",
                    f"{ph['worker_emission']['ns_per_byte']:.5f}",
                    f"{ph['worker_rle1_crc']['ns_per_byte']:.5f}",
                    f"{ph['worker_failed_attempt']['ns_per_byte']:.5f}",
                    f"{ph['worker_fallback_invert']['ns_per_byte']:.5f}",
                    f"{ph['worker_other']['ns_per_byte']:.5f}",
                    f"{ph['worker_wait_job']['core_ms']:.3f}",
                    f"{a['active_workers_mean']:.3f}",
                    f"{ph['reader_wait']['core_ms']:.3f}",
                    f"{ph['reader_consume']['core_ms']:.3f}",
                ]
            )
        )
    (out_dir / "phase_table.tsv").write_text("\n".join(tsv_lines) + "\n", encoding="utf-8")

    # Write routes.tsv
    route_lines = [
        "arm\tstanding\troute\tblocks\tdecoded_bytes\tbyte_share_pct\tslot_prep_ms\tinduction_ms\twire_ms\temission_ms\tfailed_attempt_ms\tfallback_invert_ms"
    ]
    for arm in ARMS:
        a = arm_summaries[arm]
        for rn, r in a["routes"].items():
            route_lines.append(
                f"{arm}\t{a['standing']}\t{rn}\t{r['blocks']}\t{r['decoded_bytes']}\t"
                f"{r['byte_share_pct']:.4f}\t{r['slot_prep_ms']:.3f}\t{r['induction_ms']:.3f}\t"
                f"{r['wire_ms']:.3f}\t{r['emission_ms']:.3f}\t{r['failed_attempt_ms']:.3f}\t"
                f"{r['fallback_invert_ms']:.3f}"
            )
    (out_dir / "routes.tsv").write_text("\n".join(route_lines) + "\n", encoding="utf-8")

    # Write human-readable report.md
    md = [
        f"# T97 Shipped Parallel-Decoder Phase Table ({'SMOKE' if smoke else 'i9 PHYSICAL'})",
        "",
        f"- **Status:** `{status}`" + (f" (warnings: {', '.join(warnings)})" if warnings else ""),
        f"- **Workload:** `{manifest['workload']}` (`{exp_bytes:,}` decoded bytes; `{manifest['requested_threads']}` requested threads -> `{sh['resolved_workers']}` workers, window `{sh['resolved_window']}`)",
        f"- **Host:** `{manifest['host']['cpu_model']}` (`{manifest['host']['hostname']}`, kernel `{manifest['host']['kernel']}`)",
        f"- **Throughput-limiting stage (`shipped_open`):** **`{limiting_stage}`**",
        f"- **Most promising operation to remove:** {most_promising_op}",
        "",
        "## Phase Table (ns/decoded byte; scanner separate from workers)",
        "",
        "| Arm | Standing | Uninst wall (ms) | GB/s | prof/uninst | Scan Huff (ns/B) | RunForm (ns/B) | SlotPrep (ns/B) | Induce (ns/B) | Wire (ns/B) | Emit/Walk (ns/B) | RLE1/CRC (ns/B) | Failed (ns/B) | Fallback (ns/B) | Active W |",
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for arm in ARMS:
        a = arm_summaries[arm]
        ph = a["phases"]
        ov = a["profile_over_uninst"]["median"]
        ov_s = f"{ov:.4f}×" if ov is not None else "n/a"
        md.append(
            f"| `{arm}` | {a['standing']} | {a['uninst_wall_ms']:.2f} | {a['uninst_gb_per_s']:.3f} | {ov_s} | "
            f"{ph['scan_huffman']['ns_per_byte']:.4f} | {ph['worker_run_formation']['ns_per_byte']:.4f} | "
            f"{ph['worker_slot_prep']['ns_per_byte']:.4f} | {ph['worker_induction']['ns_per_byte']:.4f} | "
            f"{ph['worker_wire']['ns_per_byte']:.4f} | {ph['worker_emission']['ns_per_byte']:.4f} | "
            f"{ph['worker_rle1_crc']['ns_per_byte']:.4f} | {ph['worker_failed_attempt']['ns_per_byte']:.4f} | "
            f"{ph['worker_fallback_invert']['ns_per_byte']:.4f} | {a['active_workers_mean']:.2f}/{a['worker_threads_observed']} |"
        )
    md += [
        "",
        "## Diagnostic Forced-Kernel Comparisons (ONLY on routes changed; NOT shipped)",
        "",
        "| Candidate | Route family | Verdict | Uninst wall ratio (95% CI) | Induction ns ratio | Whole cycles ratio |",
        "|---|---|---|---|---|---|",
    ]
    for cand, d in diag_results.items():
        wr = d["uninst_wall_ratio"]
        ir = d["induction_ns_ratio"]
        cr = d["whole_cycles_ratio"]
        wr_s = (
            f"{wr['median']:.4f}× [{wr['ci_lo']:.4f}, {wr['ci_hi']:.4f}]"
            if wr["median"] is not None
            else "n/a"
        )
        ir_s = f"{ir['median']:.4f}×" if ir["median"] is not None else "n/a"
        cr_s = f"{cr['median']:.4f}×" if cr["median"] is not None else "n/a"
        md.append(
            f"| `{cand}` | {d['description']} | **{d['verdict']}** | {wr_s} | {ir_s} | {cr_s} |"
        )
    (out_dir / "report.md").write_text("\n".join(md) + "\n", encoding="utf-8")

    outcome = (
        f"{status} {limiting_stage} "
        f"shipped_open={sh['uninst_wall_ms']:.2f}ms ({sh['uninst_gb_per_s']:.3f}GB/s) "
        f"scan_busy={100.0 * scan_busy_share:.1f}% "
        f"active_w={sh['active_workers_mean']:.2f}/{w_cnt} "
        f"largest_worker={largest_worker_phase}"
    )
    if validity_errors:
        outcome += " ERRORS=" + "; ".join(validity_errors[:3])
    (out_dir / "outcome.txt").write_text(outcome + "\n", encoding="utf-8")
    print(outcome)
    return summary


def main() -> None:
    """CLI entry point for `physical.py run` and `physical.py score`."""
    ap = argparse.ArgumentParser(description="T97 shipped parallel-decoder phase table benchmark")
    sub = ap.add_subparsers(dest="cmd", required=True)

    pr = sub.add_parser("run")
    pr.add_argument("out_dir", type=Path)
    pr.add_argument("--smoke", action="store_true")
    pr.add_argument("--rounds", type=int, default=None)
    pr.add_argument("--threads", type=int, default=DEFAULT_THREADS)

    ps = sub.add_parser("score")
    ps.add_argument("out_dir", type=Path)

    args = ap.parse_args()
    if args.cmd == "run":
        rounds = (
            args.rounds
            if args.rounds is not None
            else (SMOKE_ROUNDS if args.smoke else DEFAULT_ROUNDS)
        )
        run_experiment(args.out_dir, smoke=args.smoke, rounds=rounds, threads=args.threads)
    elif args.cmd == "score":
        score_experiment(args.out_dir)


if __name__ == "__main__":
    main()
