"""Per-variant hardware counter collection (cycles, instructions, IPC, branch misses, Top-Down L1).

Runtime PMU discovery delegates to ``research/explorations/stage-counters-i9/discover_pmu.py``
(sysfs + ``perf list``; never gates by CPU model name). Single-threaded per-variant bracketing
uses ``perf stat --delay=-1 --control fifo:CTL,ACK`` so dump loading, warmup, and teardown are
excluded from every hardware counter.

Top-Down L1 formulas (single-threaded, pipeline width = 4 on Skylake/Comet Lake ``sysfs_skl``,
or hardware ``slots`` on Ice Lake+ ``topdown_slots``):
- ``sysfs_skl``:
  - ``slots = 4 * cpu_clk_unhalted.thread``
  - ``retiring = uops_retired.retire_slots / slots``
  - ``bad_spec = (uops_issued.any - uops_retired.retire_slots + 4 * int_misc.recovery_cycles) / slots``
  - ``frontend = idq_uops_not_delivered.core / slots``
  - ``backend = 1 - (retiring + bad_spec + frontend)``
- ``topdown_slots``:
  - ``retiring = topdown-retiring / slots``, etc.
"""

from __future__ import annotations

import csv
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

# Only the core + Top-Down L1 passes are needed for the fast <10 min loop.
WANTED_PASSES = ("core", "td_l1a", "td_l1b", "td_l1")


def discover_pmu(repo_root: Path) -> dict:
    """Run stage-counters-i9/discover_pmu.py to inspect host PMU capabilities at runtime."""
    script = repo_root / "research" / "explorations" / "stage-counters-i9" / "discover_pmu.py"
    if not shutil.which("perf"):
        return {
            "available": False,
            "reason": "perf binary not found on PATH",
            "passes": [],
            "pmus": [],
            "unavailable": [{"scope": "perf", "reason": "perf binary not found on PATH"}],
        }
    if not script.is_file():
        return {
            "available": False,
            "reason": f"missing {script}",
            "passes": [],
            "pmus": [],
            "unavailable": [{"scope": "discover_pmu", "reason": "script missing"}],
        }
    with tempfile.TemporaryDirectory(prefix="mibz2-pmu-") as tmp_s:
        tmp = Path(tmp_s)
        jout = tmp / "pmu.json"
        tout = tmp / "pmu.tsv"
        res = subprocess.run(
            ["python3", str(script), "--json-out", str(jout), "--tsv-out", str(tout)],
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode != 0 or not jout.is_file():
            return {
                "available": False,
                "reason": f"discover_pmu failed ({res.returncode}): {res.stderr.strip()[-300:]}",
                "passes": [],
                "pmus": [],
                "unavailable": [{"scope": "discover_pmu", "reason": res.stderr.strip()[-200:]}],
            }
        plan = json.loads(jout.read_text())
    passes = [p for p in plan.get("passes", []) if p.get("name") in WANTED_PASSES]
    available = bool(passes)
    reason = (
        "" if available else "no runnable HW passes discovered (check perf_event_paranoid / VM PMU)"
    )
    return {
        "available": available,
        "reason": reason,
        "perf_event_paranoid": plan.get("perf_event_paranoid"),
        "perf_version": plan.get("perf_version"),
        "hybrid": plan.get("hybrid", False),
        "pmus": plan.get("pmus", []),
        "passes": passes,
        "unavailable": plan.get("unavailable", []),
    }


def _perf_event_spec(pdef: dict) -> tuple[str, list[tuple[str, str]]]:
    """Build perf stat -e spec and ordered (perf_event, logical_label) mapping."""
    specs = []
    mapping = []
    for _pmu_name, evs in pdef.get("per_pmu", {}).items():
        ev_list = [e["perf_event"] for e in evs]
        if ev_list and ev_list[0].endswith("/slots/"):
            specs.append("{" + ",".join(ev_list) + "}")
        else:
            specs.extend(ev_list)
        for e in evs:
            mapping.append((e["perf_event"], e.get("label") or e["name"]))
    return ",".join(specs), mapping


def parse_perf_csv(csv_text: str, mapping: list[tuple[str, str]]) -> dict[str, float]:
    """Parse `perf stat -x,` output into {logical_event_label: value}."""
    by_event: dict[str, str] = {}
    for perf_ev, logical in mapping:
        by_event[perf_ev] = logical
        by_event[perf_ev.rstrip(":u").rstrip(":k")] = logical
        if "/" in perf_ev:
            inner = perf_ev.split("/", 1)[1].rsplit("/", 1)[0]
            by_event.setdefault(inner, logical)

    out: dict[str, float] = {}
    for line in csv_text.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        row = next(csv.reader([line]))
        if len(row) < 3:
            continue
        val_s, _unit, ev_name = row[0].strip(), row[1].strip(), row[2].strip()
        if not val_s or val_s.startswith("<"):
            continue
        try:
            val = float(val_s)
        except ValueError:
            continue
        logical = by_event.get(ev_name)
        if logical is None:
            base = ev_name.split(":", 1)[0]
            logical = by_event.get(base)
        if logical is None and "/" in ev_name:
            inner = ev_name.split("/", 1)[1].rsplit("/", 1)[0]
            logical = by_event.get(inner)
        if logical is not None:
            out[logical] = out.get(logical, 0.0) + val
    return out


def compute_metrics(
    raw_medians: dict[str, float],
    inner_rounds: int,
    topdown_mode: str,
) -> dict:
    """Compute per-pass cycles, instructions, IPC, branch misses, and Top-Down L1 percentages."""
    scale = float(max(inner_rounds, 1))
    cycles = raw_medians.get("cycles", 0.0) / scale
    insns = raw_medians.get("instructions", 0.0) / scale
    branches = raw_medians.get("branches", 0.0) / scale
    br_miss = raw_medians.get("branch_misses", 0.0) / scale
    ipc = (insns / cycles) if cycles > 0 else None
    br_miss_pct = (100.0 * br_miss / branches) if branches > 0 else None

    topdown: dict[str, float | None] = {
        "mode": topdown_mode,
        "retiring_pct": None,
        "bad_spec_pct": None,
        "frontend_pct": None,
        "backend_pct": None,
    }
    if topdown_mode == "sysfs_skl":
        # Single active thread with idle SMT sibling (stage-counters-i9/readback/rescore_smt.py):
        # perf stat applies the kernel's sysfs scale=2.0 to topdown-total-slots and
        # topdown-recovery-bubbles, so sa = 2 * THREAD_ANY and true single-thread slots = 2 * sa.
        sa = raw_medians.get("td_l1a:topdown_total_slots", 0.0)
        sb = raw_medians.get("td_l1b:topdown_total_slots", 0.0)
        if sa > 0 and sb > 0:
            ret = raw_medians.get("td_l1a:topdown_slots_retired", 0.0) / (2.0 * sa)
            fe = raw_medians.get("td_l1a:topdown_fetch_bubbles", 0.0) / (2.0 * sa)
            iss = raw_medians.get("td_l1b:topdown_slots_issued", 0.0) / (2.0 * sb)
            rec = raw_medians.get("td_l1b:topdown_recovery_bubbles", 0.0) / sb
            bs = iss - ret + rec
            be = 1.0 - ret - fe - bs
            topdown["retiring_pct"] = round(100.0 * ret, 2)
            topdown["bad_spec_pct"] = round(100.0 * bs, 2)
            topdown["frontend_pct"] = round(100.0 * fe, 2)
            topdown["backend_pct"] = round(100.0 * be, 2)
    elif topdown_mode == "topdown_slots":
        slots = raw_medians.get("td_l1:slots") or raw_medians.get("slots", 0.0)
        if slots > 0:
            for key, ev in (
                ("retiring_pct", "topdown_retiring"),
                ("bad_spec_pct", "topdown_bad_spec"),
                ("frontend_pct", "topdown_fe_bound"),
                ("backend_pct", "topdown_be_bound"),
            ):
                val = raw_medians.get(f"td_l1:{ev}", raw_medians.get(ev))
                if val is not None:
                    topdown[key] = round(100.0 * val / slots, 2)

    return {
        "cycles": round(cycles, 1) if cycles > 0 else None,
        "instructions": round(insns, 1) if insns > 0 else None,
        "ipc": round(ipc, 4) if ipc is not None else None,
        "branches": round(branches, 1) if branches > 0 else None,
        "branch_misses": round(br_miss, 1) if br_miss > 0 else None,
        "branch_miss_pct": round(br_miss_pct, 3) if br_miss_pct is not None else None,
        "topdown": topdown,
    }


def _pin_prefix(pin_cpu: bool) -> list[str]:
    if not pin_cpu or not shutil.which("taskset"):
        return []
    allowed = sorted(os.sched_getaffinity(0))
    if not allowed:
        return []
    return ["taskset", "-c", str(allowed[0])]


def measure_variant_counters(
    pmu_plan: dict,
    cmd: list[str],
    env_extra: dict[str, str],
    reps: int = 3,
    inner_rounds: int = 5,
    pin_cpu: bool = True,
    timeout: float = 120.0,
) -> dict:
    """Measure per-variant HW counters using perf stat --delay=-1 --control fifo:CTL,ACK."""
    if not pmu_plan.get("available"):
        return {"available": False, "reason": pmu_plan.get("reason", "PMU unavailable")}

    topdown_mode = "none"
    for pmu in pmu_plan.get("pmus", []):
        mode = pmu.get("topdown_mode") or pmu.get("topdown")
        if mode and mode != "none":
            topdown_mode = mode
            break

    pin = _pin_prefix(pin_cpu)
    raw_medians: dict[str, float] = {}
    pass_errors: list[str] = []

    with tempfile.TemporaryDirectory(prefix="mibz2-perf-ctl-") as tmp_s:
        tmp = Path(tmp_s)
        ctl = tmp / "ctl.fifo"
        ack = tmp / "ack.fifo"
        os.mkfifo(ctl)
        os.mkfifo(ack)

        for pdef in pmu_plan["passes"]:
            pname = pdef["name"]
            spec, mapping = _perf_event_spec(pdef)
            if not spec:
                continue
            per_ev_samples: dict[str, list[float]] = {}
            for r in range(reps):
                csv_out = tmp / f"{pname}-r{r}.csv"
                perf_cmd = [
                    *pin,
                    "perf",
                    "stat",
                    "--delay=-1",
                    "--control",
                    f"fifo:{ctl},{ack}",
                    "-x,",
                    "-e",
                    spec,
                    "-o",
                    str(csv_out),
                    "--",
                    *cmd,
                ]
                env = {
                    **os.environ,
                    **env_extra,
                    "KERNEL_BENCH_PERF_CTL": str(ctl),
                    "KERNEL_BENCH_PERF_ACK": str(ack),
                    "KERNEL_BENCH_COUNTER_REPS": str(inner_rounds),
                }
                proc = subprocess.run(
                    perf_cmd,
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=timeout,
                    check=False,
                )
                if proc.returncode != 0 or not csv_out.is_file():
                    pass_errors.append(
                        f"{pname} r{r}: rc={proc.returncode} {proc.stderr.strip()[-160:]}"
                    )
                    continue
                parsed = parse_perf_csv(csv_out.read_text(), mapping)
                for k, v in parsed.items():
                    per_ev_samples.setdefault(k, []).append(v)

            for k, vals in per_ev_samples.items():
                med = statistics.median(vals)
                raw_medians[k] = med
                raw_medians[f"{pname}:{k}"] = med

    metrics = compute_metrics(raw_medians, inner_rounds, topdown_mode)
    metrics["available"] = True
    metrics["reps"] = reps
    metrics["inner_rounds"] = inner_rounds
    if pass_errors:
        metrics["warnings"] = pass_errors
    return metrics
