#!/usr/bin/env python3
r"""Paired randomized runner for the five-factor (S/C/M/R/D) ideal-parts screen.

Produces raw per-invocation telemetry (raw_runs.jsonl) and normalized rows matching
frontier/tools/model_pressure.contrasts (normalized_rows.jsonl) for one frozen cell.

Usage:
    python3 research/ideal-screen/runner.py plan --corpus PATH --expected-sha256 HEX \
        --threads 10 --rounds 12 --placement unpinned --out plan.json
    python3 research/ideal-screen/runner.py run --plan plan.json --bin BIN \
        [--real-bin REAL_BIN] --out DIR [--perf] [--timeout 180]
"""

from __future__ import annotations

import argparse
import hashlib
import itertools
import json
import math
import os
import platform
import random
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

FACTORS_5 = ("S", "C", "M", "R", "D")
FACTORS_4 = ("S", "M", "R", "D")
FACTORS = FACTORS_5
VALID_FACTOR_SETS: dict[tuple[str, ...], str] = {
    FACTORS_5: "five-factor-scmrd-paired-screen",
    FACTORS_4: "four-factor-smrd-paired-screen",
}


def arms_for_factors(factors: tuple[str, ...] | list[str]) -> tuple[str, ...]:
    """Return canonical all-real, single, and pair arm names for a supported factor tuple."""
    ft = tuple(factors)
    if ft not in VALID_FACTOR_SETS:
        raise ValueError(f"unsupported factor set: {factors!r}")
    return tuple(
        "".join(parts) or "none" for size in (0, 1, 2) for parts in itertools.combinations(ft, size)
    )


ARMS = arms_for_factors(FACTORS)
REAL_CONTROL_ARM = "real-default"
PERF_EVENTS = "cycles,ref-cycles,instructions,LLC-load-misses"
MIN_ROUNDS = 8
HYSTERESIS_SETTLE_MIN = 0.0
HYSTERESIS_SETTLE_SAFE = 1.0
ROOT = Path(__file__).resolve().parents[2]


def arm_factors(arm: str, factors: tuple[str, ...] | list[str] = FACTORS) -> list[str]:
    """Return factor list for model_pressure.contrasts."""
    if arm == "none":
        return []
    return [f for f in factors if f in arm]


def sha256_file(path: Path) -> str:
    """Stream SHA-256 of a file without loading large corpora twice."""
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def parse_lscpu_e(text: str) -> list[list[int]]:
    """Parse `lscpu -e` output into physical-core CPU lists [[cpu, sibling], ...]."""
    lines = [ln for ln in text.splitlines() if ln.strip()]
    if not lines:
        return []
    head = lines[0].split()
    if "CPU" not in head or "CORE" not in head:
        return []
    cpu_i, core_i = head.index("CPU"), head.index("CORE")
    cores: dict[int, list[int]] = {}
    for ln in lines[1:]:
        cols = ln.split()
        if len(cols) > max(cpu_i, core_i) and cols[cpu_i].isdigit() and cols[core_i].isdigit():
            cores.setdefault(int(cols[core_i]), []).append(int(cols[cpu_i]))
    return [sorted(cs) for _, cs in sorted(cores.items())]


def detect_host_info() -> dict[str, Any]:
    """Collect host CPU model, kernel, topology and perf availability."""
    cpu_model = platform.processor() or "unknown"
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.exists():
        for ln in cpuinfo.read_text(encoding="utf-8", errors="replace").splitlines():
            if ln.startswith("model name") and ":" in ln:
                cpu_model = ln.split(":", 1)[1].strip()
                break
    lscpu_text = ""
    try:
        lscpu_text = subprocess.check_output(["lscpu", "-e"], text=True, stderr=subprocess.DEVNULL)
    except OSError:
        pass
    cores = parse_lscpu_e(lscpu_text)
    governor = None
    gov_path = Path("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
    if gov_path.exists():
        try:
            governor = gov_path.read_text(encoding="utf-8").strip()
        except OSError:
            pass
    return {
        "cpu_model": cpu_model,
        "kernel": platform.release(),
        "logical_cpus": os.cpu_count(),
        "physical_cores": len(cores) if cores else None,
        "topology": cores,
        "governor": governor,
    }


def detect_git_identity() -> dict[str, Any]:
    """Read HEAD SHA and performance-input fingerprint from frontier.py when available."""
    head = None
    dirty = None
    perf_fp = None
    try:
        head = subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True
        ).strip()
        st = subprocess.check_output(
            ["git", "-C", str(ROOT), "status", "--porcelain"], text=True
        ).strip()
        dirty = bool(st)
    except (OSError, subprocess.CalledProcessError):
        pass
    if head:
        tools_dir = str(ROOT / "frontier" / "tools")
        if tools_dir not in sys.path:
            sys.path.insert(0, tools_dir)
        try:
            import frontier as f  # type: ignore[import-not-found]

            fp = f.performance_input_fingerprint(head)
            perf_fp = fp.get("full_sha256")
        except Exception:
            perf_fp = None
    return {"head": head, "dirty": dirty, "performance_fingerprint": perf_fp}


def validate_settle(settle: float) -> None:
    """Reject settle values in (0, 1.0) that trigger i9 HWP ramp-up hysteresis."""
    if settle < 0 or (HYSTERESIS_SETTLE_MIN < settle < HYSTERESIS_SETTLE_SAFE):
        raise ValueError(
            f"settle={settle} is disallowed: use 0.0 (back-to-back) or >= 1.0 (e.g. 2.0) "
            "to avoid the i9-10900K 0.2 s HWP clock-mode hysteresis trap"
        )


def resolve_placement(
    placement: str, threads: int, topology: list[list[int]], scanner_cpu: int | None
) -> dict[str, Any]:
    """Derive taskset CPU mask and optional scanner CPU for the chosen placement."""
    if placement == "unpinned":
        return {"mode": "unpinned", "taskset_cpus": None, "scanner_cpu": None}
    if not topology:
        raise ValueError(f"placement={placement!r} requires physical core topology from lscpu -e")
    if placement == "spread":
        if len(topology) < threads:
            raise ValueError(
                f"placement='spread' for {threads} threads requires >= {threads} physical cores "
                f"(found {len(topology)})"
            )
        cpus = [core[0] for core in topology[:threads]]
        return {"mode": "spread", "taskset_cpus": cpus, "scanner_cpu": None}
    if placement == "scanner-pinned":
        scpu = topology[0][0] if scanner_cpu is None else scanner_cpu
        score = next((cs for cs in topology if scpu in cs), None)
        if score is None:
            raise ValueError(f"scanner_cpu={scpu} not found in lscpu topology")
        others = [c for cs in topology for c in cs if c not in score]
        if not others:
            raise ValueError("scanner-pinned requires at least two physical cores")
        return {
            "mode": "scanner-pinned",
            "taskset_cpus": others,
            "scanner_cpu": scpu,
            "scanner_core": score,
            "real_control_cpus": sorted(others + score),
        }
    raise ValueError(f"unknown placement: {placement!r}")


def build_plan(
    *,
    corpus: Path,
    expected_sha256: str,
    threads: int,
    rounds: int,
    placement: str,
    settle: float,
    prespin_ms: int,
    seed: int,
    include_real_control: bool,
    factors: tuple[str, ...] | list[str] = FACTORS,
    scanner_cpu: int | None = None,
    label: str | None = None,
    host_info: dict[str, Any] | None = None,
    git_info: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Construct a frozen cell plan dict."""
    ft = tuple(factors)
    if ft not in VALID_FACTOR_SETS:
        raise ValueError(f"unsupported factors: {factors!r}")
    if rounds < MIN_ROUNDS:
        raise ValueError(f"rounds={rounds} < {MIN_ROUNDS} (MODEL.md minimum)")
    if threads <= 0:
        raise ValueError(f"threads must be positive, got {threads}")
    if len(expected_sha256) != 64 or any(c not in "0123456789abcdef" for c in expected_sha256):
        raise ValueError("expected_sha256 must be a 64-character lowercase hex digest")
    validate_settle(settle)
    host = detect_host_info() if host_info is None else host_info
    git_id = detect_git_identity() if git_info is None else git_info
    place = resolve_placement(placement, threads, host.get("topology") or [], scanner_cpu)
    screen_arms = list(arms_for_factors(ft))
    arms = screen_arms + ([REAL_CONTROL_ARM] if include_real_control else [])
    corpus_sha = sha256_file(corpus)
    cell_label = label or f"{corpus.name} {threads}T {placement} ({host['cpu_model']})"
    return {
        "schema": 1,
        "design": VALID_FACTOR_SETS[ft],
        "label": cell_label,
        "factors": list(ft),
        "screen_arms": screen_arms,
        "arms": arms,
        "include_real_control": include_real_control,
        "requested_threads": threads,
        "rounds": rounds,
        "settle_s": settle,
        "prespin_ms": prespin_ms,
        "seed": seed,
        "placement": place,
        "corpus_path": str(corpus.resolve()),
        "corpus_bytes": corpus.stat().st_size,
        "corpus_sha256": corpus_sha,
        "expected_output_sha256": expected_sha256,
        "host": {k: v for k, v in host.items() if k != "topology"},
        "git": git_id,
    }


def parse_perf_csv(text: str) -> dict[str, Any]:
    """Parse `perf stat -x,` output into event counts and enabled percentages."""
    events: dict[str, Any] = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(",")
        if len(parts) > 2 and "/" in parts[2] and not parts[2].rstrip().endswith("/"):
            end = next((i for i in range(3, len(parts)) if parts[i].rstrip().endswith("/")), None)
            if end is not None:
                parts = parts[:2] + [",".join(parts[2 : end + 1])] + parts[end + 1 :]
        if len(parts) < 3:
            continue
        raw_val, _unit, name = parts[0].strip(), parts[1].strip(), parts[2].strip()
        pct: float | None = None
        if len(parts) >= 5 and parts[4].strip():
            try:
                parsed_pct = float(parts[4].strip())
                pct = parsed_pct if math.isfinite(parsed_pct) else None
            except ValueError:
                pct = None
        try:
            parsed_val = float(raw_val)
            val: float | None = parsed_val if math.isfinite(parsed_val) else None
        except ValueError:
            val = None
        events[name] = {"value": val, "enabled_pct": pct}
    return events


def run_child_wait4(
    cmd: list[str], *, env: dict[str, str], timeout: float | None
) -> dict[str, Any]:
    """Run one child process, returning exit code, stdout, stderr and per-child rusage."""
    with (
        tempfile.TemporaryFile(mode="w+b") as out_f,
        tempfile.TemporaryFile(mode="w+b") as err_f,
    ):
        proc = subprocess.Popen(cmd, stdout=out_f, stderr=err_f, env=env, start_new_session=True)
        timed_out = False

        def kill_child() -> None:
            nonlocal timed_out
            timed_out = True
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except OSError:
                try:
                    proc.kill()
                except OSError:
                    pass

        timer = threading.Timer(timeout, kill_child) if timeout and timeout > 0 else None
        if timer:
            timer.start()
        try:
            _pid, status, rusage = os.wait4(proc.pid, 0)
        finally:
            if timer:
                timer.cancel()
        rc = os.waitstatus_to_exitcode(status)
        proc.returncode = rc
        out_f.seek(0)
        err_f.seek(0)
        stdout = out_f.read().decode("utf-8", errors="replace")
        stderr = err_f.read().decode("utf-8", errors="replace")
        return {
            "rc": rc,
            "timed_out": timed_out,
            "stdout": stdout,
            "stderr": stderr,
            "user_s": rusage.ru_utime,
            "sys_s": rusage.ru_stime,
            "maxrss_kib": rusage.ru_maxrss,
        }


def run_plan(
    plan: dict[str, Any],
    *,
    screen_bin: Path,
    real_bin: Path | None,
    out_dir: Path,
    use_perf: bool,
    timeout: float,
    prewarm_s: float,
    perf_scope: str = "timed",
) -> dict[str, Any]:
    """Execute all randomized paired rounds and emit raw_runs.jsonl + normalized_rows.jsonl."""
    if plan["include_real_control"] and real_bin is None:
        raise ValueError("plan includes real-default control, so --real-bin is required")
    if perf_scope not in ("timed", "whole"):
        raise ValueError(f"unknown perf_scope: {perf_scope!r} (expected 'timed' or 'whole')")
    validate_settle(float(plan["settle_s"]))
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "plan.json").write_text(
        json.dumps(plan, indent=2, sort_keys=False) + "\n", encoding="utf-8"
    )
    corpus = plan["corpus_path"]
    threads = str(plan["requested_threads"])
    expected_sha = plan["expected_output_sha256"]
    prespin_ms = int(plan.get("prespin_ms", 0))
    settle_s = float(plan["settle_s"])
    placement = plan["placement"]
    taskset_cpus = placement.get("taskset_cpus")
    real_control_cpus = placement.get("real_control_cpus", taskset_cpus)
    scanner_cpu = placement.get("scanner_cpu")
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "LANG": "C", "LC_ALL": "C"}

    if prewarm_s > 0:
        t_end = time.monotonic() + prewarm_s
        while time.monotonic() < t_end:
            warm_cmd = [str(screen_bin), corpus, threads, "none", expected_sha]
            if scanner_cpu is not None:
                warm_cmd += ["--scanner-cpu", str(scanner_cpu)]
            if taskset_cpus:
                warm_cmd = ["taskset", "-c", ",".join(map(str, taskset_cpus))] + warm_cmd
            run_child_wait4(warm_cmd, env=env, timeout=timeout or None)

    raw_path = out_dir / "raw_runs.jsonl"
    norm_path = out_dir / "normalized_rows.jsonl"
    position = 0
    failed = 0
    total = 0

    with (
        raw_path.open("w", encoding="utf-8") as raw_fh,
        norm_path.open("w", encoding="utf-8") as norm_fh,
    ):
        for rnd in range(int(plan["rounds"])):
            arms = list(plan["arms"])
            random.Random(int(plan["seed"]) * 1000 + rnd).shuffle(arms)
            for order, arm in enumerate(arms):
                total += 1
                if settle_s > 0:
                    time.sleep(settle_s)
                if arm == REAL_CONTROL_ARM:
                    base_cmd = [str(real_bin), corpus, threads, expected_sha]
                    if prespin_ms > 0:
                        base_cmd += ["--prespin-ms", str(prespin_ms)]
                    arm_taskset = real_control_cpus
                else:
                    base_cmd = [str(screen_bin), corpus, threads, arm, expected_sha]
                    if scanner_cpu is not None:
                        base_cmd += ["--scanner-cpu", str(scanner_cpu)]
                    if prespin_ms > 0:
                        base_cmd += ["--prespin-ms", str(prespin_ms)]
                    arm_taskset = taskset_cpus

                perf_file: Path | None = None
                fifo_dir: tempfile.TemporaryDirectory[str] | None = None
                cmd = list(base_cmd)
                recorded_scope = "timed-pass" if perf_scope == "timed" else "whole-process"
                try:
                    if use_perf and perf_scope == "timed":
                        fifo_dir = tempfile.TemporaryDirectory(prefix="ideal-perf-ctl-")
                        ctl_fifo = Path(fifo_dir.name) / "ctl"
                        ack_fifo = Path(fifo_dir.name) / "ack"
                        os.mkfifo(ctl_fifo)
                        os.mkfifo(ack_fifo)
                        cmd += ["--perf-ctl-fifo", str(ctl_fifo), "--perf-ack-fifo", str(ack_fifo)]
                    if arm_taskset:
                        cmd = ["taskset", "-c", ",".join(map(str, arm_taskset))] + cmd
                    if use_perf:
                        fd, pstr = tempfile.mkstemp(prefix="ideal-perf-", suffix=".csv")
                        os.close(fd)
                        perf_file = Path(pstr)
                        perf_prefix = ["perf", "stat"]
                        if perf_scope == "timed":
                            assert fifo_dir is not None
                            ctl_fifo = Path(fifo_dir.name) / "ctl"
                            ack_fifo = Path(fifo_dir.name) / "ack"
                            perf_prefix += ["-D", "-1", f"--control=fifo:{ctl_fifo},{ack_fifo}"]
                        perf_prefix += ["-x,", "-o", str(perf_file), "-e", PERF_EVENTS, "--"]
                        cmd = perf_prefix + cmd

                    res = run_child_wait4(cmd, env=env, timeout=timeout or None)
                    perf_data = None
                    if perf_file is not None and perf_file.exists():
                        perf_data = {
                            "scope": recorded_scope,
                            "events": parse_perf_csv(
                                perf_file.read_text(encoding="utf-8", errors="replace")
                            ),
                        }
                finally:
                    if perf_file is not None:
                        perf_file.unlink(missing_ok=True)
                    if fifo_dir is not None:
                        fifo_dir.cleanup()

                meta = {
                    "round": rnd,
                    "order": order,
                    "position": position,
                    "arm": arm,
                    "user_s": res["user_s"],
                    "sys_s": res["sys_s"],
                    "maxrss_kib": res["maxrss_kib"],
                    "perf": perf_data,
                }
                position += 1

                if res["timed_out"] or res["rc"] != 0 or not res["stdout"].strip():
                    failed += 1
                    rec = {
                        **meta,
                        "termination": "timeout" if res["timed_out"] else "failed",
                        "rc": res["rc"],
                        "stderr": res["stderr"][-2000:],
                    }
                else:
                    try:
                        child_row = json.loads(res["stdout"].strip().splitlines()[-1])
                        rec = {**child_row, **meta}
                    except json.JSONDecodeError as exc:
                        failed += 1
                        rec = {
                            **meta,
                            "termination": "failed",
                            "rc": res["rc"],
                            "stderr": f"invalid JSON: {exc}; stdout={res['stdout'][-500:]}",
                        }

                raw_fh.write(json.dumps(rec, separators=(",", ":")) + "\n")
                raw_fh.flush()

                plan_factors = tuple(plan.get("factors", FACTORS))
                screen_arm_set = set(arms_for_factors(plan_factors))
                if arm in screen_arm_set:
                    norm_row = {
                        "round": rnd,
                        "ideal": arm_factors(arm, plan_factors),
                        "wall": rec.get("wall"),
                        "termination": rec.get("termination"),
                        "out": rec.get("out"),
                        "hash": rec.get("hash"),
                    }
                    norm_fh.write(json.dumps(norm_row, separators=(",", ":")) + "\n")
                    norm_fh.flush()

    summary = {"total": total, "failed": failed, "rounds": plan["rounds"], "out_dir": str(out_dir)}
    return summary


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint for plan and run subcommands."""
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)

    pp = sub.add_parser("plan", help="Write a frozen cell plan.json")
    pp.add_argument("--corpus", type=Path, required=True)
    pp.add_argument("--expected-sha256", required=True)
    pp.add_argument("--threads", type=int, required=True)
    pp.add_argument("--rounds", type=int, default=12)
    pp.add_argument(
        "--factors",
        choices=("SCMRD", "SMRD"),
        default="SCMRD",
        help="Factor set to screen (default: SCMRD five-factor screen including C)",
    )
    pp.add_argument(
        "--placement", choices=("unpinned", "spread", "scanner-pinned"), default="unpinned"
    )
    pp.add_argument("--scanner-cpu", type=int, default=None)
    pp.add_argument("--settle", type=float, default=0.0)
    pp.add_argument("--prespin-ms", type=int, default=0)
    pp.add_argument("--seed", type=int, default=20261201)
    pp.add_argument("--no-real-control", action="store_true")
    pp.add_argument("--label", default=None)
    pp.add_argument("--out", type=Path, required=True)

    pr = sub.add_parser("run", help="Execute a frozen plan.json")
    pr.add_argument("--plan", type=Path, required=True)
    pr.add_argument("--bin", type=Path, required=True, dest="screen_bin")
    pr.add_argument("--real-bin", type=Path, default=None)
    pr.add_argument("--out", type=Path, required=True)
    pr.add_argument("--perf", action="store_true")
    pr.add_argument(
        "--perf-scope",
        choices=("timed", "whole"),
        default="timed",
        help="Scope of perf stat when --perf is enabled (default: timed via FIFO control)",
    )
    pr.add_argument("--timeout", type=float, default=180.0)
    pr.add_argument("--prewarm", type=float, default=0.0)

    args = ap.parse_args(argv)
    if args.cmd == "plan":
        plan = build_plan(
            corpus=args.corpus,
            expected_sha256=args.expected_sha256,
            threads=args.threads,
            rounds=args.rounds,
            placement=args.placement,
            settle=args.settle,
            prespin_ms=args.prespin_ms,
            seed=args.seed,
            include_real_control=not args.no_real_control,
            factors=tuple(args.factors),
            scanner_cpu=args.scanner_cpu,
            label=args.label,
        )
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(plan, indent=2) + "\n", encoding="utf-8")
        print(
            f"plan: {len(plan['arms'])} arms x {plan['rounds']} rounds "
            f"({''.join(plan['factors'])}), threads={plan['requested_threads']}, "
            f"placement={plan['placement']['mode']}"
        )
        return 0

    plan = json.loads(args.plan.read_text(encoding="utf-8"))
    summary = run_plan(
        plan,
        screen_bin=args.screen_bin,
        real_bin=args.real_bin,
        out_dir=args.out,
        use_perf=args.perf,
        timeout=args.timeout,
        prewarm_s=args.prewarm,
        perf_scope=args.perf_scope,
    )
    print(json.dumps(summary))
    return 1 if summary["failed"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
