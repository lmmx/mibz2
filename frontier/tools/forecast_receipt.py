"""Machine-readable primary-cell forecast receipts: schema, unit/pin validation,
pre-measurement chronology checks, and extractors for archived mibz2 recipes.

Motivation (research/performance-theory-gaps-eval@04288cfa):
- Preserves raw physical forecasts unchanged (no 0.40/0.92 shrinkage, no kill switch,
  no queue reordering, no change to PERFORMANCE-POLICY acceptance criteria).
- Prevents CPU-vs-wall unit mistakes (such as #3814 settle-v6 H2 reading 10T
  aggregate delta_cpu_x4_ms = -5.72 ms as wall ms, a 9.6x distortion).
- Makes prior planning adjustments explicit (such as #4111 H81's 0.60x Callgrind
  planning scale) so downstream analysis never silently double-shrinks them.
- Binds every primary-cell forecast to its observation contract, exact source/build/
  workload pins, and pre-measurement chronology against origin/evidence started.json.

Pure standard library. Integrates optionally with frontier/tools/experiment_lifecycle.py
when a schema-2 cooperative plan embeds a `forecast_receipt` object; historical plans
without `forecast_receipt` remain completely valid and unchanged.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import math
import pathlib
import re
import subprocess
import sys

SCHEMA = 1
SHA40 = re.compile(r"^[0-9a-f]{40}$")
SHA64 = re.compile(r"^[0-9a-f]{64}$")
UTC_TS = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$")
PART = r"[a-z0-9](?:[a-z0-9._]|-(?!-)){0,79}"
INVESTIGATION = re.compile(rf"^{PART}(?:--{PART})?$")
RECIPE = re.compile(r"^[A-Za-z0-9._-]+$")
ROLES = ("candidate", "baseline", "reference", "recovery_base")

PURPOSES = {
    "mechanism",
    "comparative-development",
    "transfer-confirmation",
    "adoption-qualification",
    "release-validation",
    "protocol-demo",
    "diagnostic",
}
APIS = {
    "decode_parallel",
    "decode_parallel_repeat",
    "bz_reader_parallel",
    "bz_reader_in_memory",
    "bz_reader_new",
    "par_fused_10t",
    "kernel_bench",
}
PLACEMENTS = {"unpinned", "pinned", "spread", "shared_cores", "single_thread"}
CONSUMERS = {"whole_output", "ends", "hash", "sink", "stream_read", "kernel_state"}
PROCESS_STATES = {"fresh", "warm", "repeat"}
OP_CLASSES = {"new", "recombined", "repeat_same_arm"}
EVIDENCE_TIERS = {
    "paper_only",
    "count_or_sim",
    "vm_or_kernel",
    "prior_i9_component",
    "prior_i9_same_arm",
}
VALUE_TYPES = {"point", "range_mid"}
RISK_LEVELS = {"low", "medium", "high", "unscreened"}
ADJUSTMENT_KINDS = {"none", "planning_scale"}

TOP_KEYS = {
    "schema",
    "recipe",
    "investigation",
    "purpose",
    "pins",
    "chronology",
    "primary_cells",
    "note",
}
PIN_KEYS = {"roles", "forecast_pin", "compiler", "build_profiles", "workloads", "sources"}
CHRONOLOGY_KEYS = {"frozen_at_utc", "frozen_commit", "measurement_started_utc"}
CELL_KEYS = {"cell_id", "observation_contract", "forecast", "guardrail_risk"}
CONTRACT_KEYS = {
    "workload",
    "api",
    "threads",
    "placement",
    "build_layout",
    "candidate_arm",
    "baseline_arm",
    "clock_metric",
    "consumer",
    "process_state",
}
FORECAST_KEYS = {
    "quantity",
    "unit",
    "value_type",
    "value",
    "range_lo",
    "range_hi",
    "parent_wall_ms",
    "parent_wall_unit",
    "forecast_wall_ms",
    "delta_wall_ms",
    "delta_pct",
    "auxiliary_cpu",
    "single_thread_critical_path",
    "op_class",
    "evidence_tier",
    "model_adjustment",
}
AUX_CPU_KEYS = {"delta_cpu_ms", "unit", "threads"}
ADJ_KEYS = {"kind", "factor", "raw_model_ratio", "raw_model_unit", "note"}
RISK_KEYS = {"level", "corpora", "screen_digest", "note"}
WORKLOAD_KEYS = {"path", "sha256", "repetitions", "out_bytes"}
PROFILE_KEYS = {"features", "rustflags", "target_cpu", "note"}

RATIO_TOL = 0.0025
ADJUSTMENT_TOL = 0.0015


def _finite(v) -> bool:
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)


def _ts(value) -> dt.datetime | None:
    if not isinstance(value, str) or not UTC_TS.fullmatch(value):
        return None
    try:
        return dt.datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=dt.timezone.utc)
    except ValueError:
        return None


def _is_safe_relpath(path) -> bool:
    if not isinstance(path, str) or not path.strip():
        return False
    p = pathlib.PurePosixPath(path)
    return not p.is_absolute() and ".." not in p.parts and not path.startswith("\\")


def _arm_base(arm: str) -> str:
    return arm.split("@", 1)[0]


def _portable_rel(path: pathlib.Path, repo_root: pathlib.Path | None = None) -> str:
    """Return a clean repo-relative POSIX path without leaking host-specific prefixes."""
    resolved = path.resolve()
    if repo_root is not None:
        try:
            return resolved.relative_to(repo_root.resolve()).as_posix()
        except ValueError:
            pass
    for parent in resolved.parents:
        if (parent / ".git").exists():
            return resolved.relative_to(parent).as_posix()
    return path.as_posix() if not path.is_absolute() else path.name


def receipt_digest(receipt: dict) -> str:
    """Canonical SHA-256 digest matching experiment_lifecycle.registration_digest."""
    return hashlib.sha256(json.dumps(receipt, sort_keys=True).encode()).hexdigest()


def _check_keys(obj: dict, allowed: set[str], prefix: str, errs: list[str]) -> None:
    extra = sorted(set(obj.keys()) - allowed)
    if extra:
        errs.append(f"{prefix}: unknown keys {extra}")


def _check_opt_str(obj: dict, key: str, prefix: str, errs: list[str]) -> None:
    if key in obj and obj[key] is not None and not isinstance(obj[key], str):
        errs.append(f"{prefix}.{key}: must be a string")


def _validate_pins(pins, errs: list[str]) -> tuple[dict, dict]:
    if not isinstance(pins, dict):
        errs.append("pins: must be an object")
        return {}, {}
    _check_keys(pins, PIN_KEYS, "pins", errs)
    roles = pins.get("roles")
    if not isinstance(roles, dict) or not SHA40.fullmatch(str(roles.get("candidate", ""))):
        errs.append("pins.roles.candidate: must be an exact 40-hex commit SHA")
    else:
        for role, sha in roles.items():
            if role not in ROLES or not isinstance(sha, str) or not SHA40.fullmatch(sha):
                errs.append(f"pins.roles.{role}: invalid role or non-40-hex SHA")
    fpin = pins.get("forecast_pin")
    if not isinstance(fpin, str) or not SHA40.fullmatch(fpin):
        errs.append("pins.forecast_pin: must be an exact 40-hex commit SHA")
    comp = pins.get("compiler")
    if not isinstance(comp, str) or not comp.strip():
        errs.append("pins.compiler: must be a non-empty toolchain string")

    profiles = pins.get("build_profiles")
    valid_profiles: dict = {}
    if not isinstance(profiles, dict) or not profiles:
        errs.append("pins.build_profiles: must be a non-empty object")
    else:
        for name, prof in profiles.items():
            if not isinstance(name, str) or not name.strip():
                errs.append("pins.build_profiles: profile name must be non-empty")
                continue
            if not isinstance(prof, dict):
                errs.append(f"pins.build_profiles.{name}: must be an object")
                continue
            _check_keys(prof, PROFILE_KEYS, f"pins.build_profiles.{name}", errs)
            _check_opt_str(prof, "target_cpu", f"pins.build_profiles.{name}", errs)
            _check_opt_str(prof, "note", f"pins.build_profiles.{name}", errs)
            feats = prof.get("features")
            if not isinstance(feats, list) or not all(isinstance(f, str) for f in feats):
                errs.append(f"pins.build_profiles.{name}.features: must be a list of strings")
            rf = prof.get("rustflags")
            if not isinstance(rf, str):
                errs.append(f"pins.build_profiles.{name}.rustflags: must be a string")
            valid_profiles[name] = prof

    workloads = pins.get("workloads")
    valid_workloads: dict = {}
    if not isinstance(workloads, dict) or not workloads:
        errs.append("pins.workloads: must be a non-empty object")
    else:
        for wid, spec in workloads.items():
            if not isinstance(wid, str) or not wid.strip():
                errs.append("pins.workloads: workload id must be non-empty")
                continue
            if not isinstance(spec, dict):
                errs.append(f"pins.workloads.{wid}: must be an object")
                continue
            _check_keys(spec, WORKLOAD_KEYS, f"pins.workloads.{wid}", errs)
            path = spec.get("path")
            sha = spec.get("sha256")
            if not _is_safe_relpath(path):
                errs.append(f"pins.workloads.{wid}.path: must be a safe relative path")
            if not isinstance(sha, str) or not SHA64.fullmatch(sha):
                errs.append(f"pins.workloads.{wid}.sha256: must be a 64-hex SHA-256")
            reps = spec.get("repetitions")
            if reps is not None and (type(reps) is not int or reps < 1):
                errs.append(f"pins.workloads.{wid}.repetitions: must be a positive int")
            ob = spec.get("out_bytes")
            if ob is not None and (type(ob) is not int or ob < 1):
                errs.append(f"pins.workloads.{wid}.out_bytes: must be a positive int")
            valid_workloads[wid] = spec

    sources = pins.get("sources")
    if sources is not None:
        if not isinstance(sources, dict):
            errs.append("pins.sources: must be an object")
        else:
            for spath, ssha in sources.items():
                if not _is_safe_relpath(spath) or not isinstance(ssha, str) or not SHA64.fullmatch(ssha):
                    errs.append(f"pins.sources.{spath}: must map a safe relative path to 64-hex SHA-256")
    return valid_profiles, valid_workloads


def _validate_chronology(chron, errs: list[str]) -> None:
    if not isinstance(chron, dict):
        errs.append("chronology: must be an object")
        return
    _check_keys(chron, CHRONOLOGY_KEYS, "chronology", errs)
    frozen = _ts(chron.get("frozen_at_utc"))
    if frozen is None:
        errs.append("chronology.frozen_at_utc: must be YYYY-MM-DDTHH:MM:SSZ")
    fc = chron.get("frozen_commit")
    if fc is not None and (not isinstance(fc, str) or not SHA40.fullmatch(fc)):
        errs.append("chronology.frozen_commit: must be a 40-hex commit SHA")
    ms = chron.get("measurement_started_utc")
    if ms is not None:
        started = _ts(ms)
        if started is None:
            errs.append("chronology.measurement_started_utc: must be YYYY-MM-DDTHH:MM:SSZ")
        elif frozen is not None and frozen >= started:
            errs.append(
                f"chronology: frozen_at_utc ({chron['frozen_at_utc']}) must precede "
                f"measurement_started_utc ({ms})"
            )


def _validate_cell(cell, idx: int, profiles: dict, workloads: dict, seen_ids: set[str], errs: list[str]) -> None:
    prefix = f"primary_cells[{idx}]"
    if not isinstance(cell, dict):
        errs.append(f"{prefix}: must be an object")
        return
    _check_keys(cell, CELL_KEYS, prefix, errs)
    cid = cell.get("cell_id")
    if not isinstance(cid, str) or not cid.strip():
        errs.append(f"{prefix}.cell_id: must be a non-empty string")
    elif cid in seen_ids:
        errs.append(f"{prefix}.cell_id: duplicate cell_id {cid!r}")
    else:
        seen_ids.add(cid)

    # 1. Observation contract
    oc = cell.get("observation_contract")
    threads = None
    if not isinstance(oc, dict):
        errs.append(f"{prefix}.observation_contract: must be an object")
    else:
        _check_keys(oc, CONTRACT_KEYS, f"{prefix}.observation_contract", errs)
        if oc.get("workload") not in workloads:
            errs.append(f"{prefix}.observation_contract.workload: {oc.get('workload')!r} not pinned in pins.workloads")
        if oc.get("api") not in APIS:
            errs.append(f"{prefix}.observation_contract.api: unknown api {oc.get('api')!r}")
        t = oc.get("threads")
        if type(t) is not int or not 1 <= t <= 1024:
            errs.append(f"{prefix}.observation_contract.threads: must be an integer in [1, 1024]")
        else:
            threads = t
        if oc.get("placement") not in PLACEMENTS:
            errs.append(f"{prefix}.observation_contract.placement: unknown placement {oc.get('placement')!r}")
        if oc.get("build_layout") not in profiles:
            errs.append(
                f"{prefix}.observation_contract.build_layout: {oc.get('build_layout')!r} not pinned in pins.build_profiles"
            )
        cand = oc.get("candidate_arm")
        base = oc.get("baseline_arm")
        if not isinstance(cand, str) or not cand.strip():
            errs.append(f"{prefix}.observation_contract.candidate_arm: must be non-empty")
        if not isinstance(base, str) or not base.strip():
            errs.append(f"{prefix}.observation_contract.baseline_arm: must be non-empty")
        if isinstance(cand, str) and isinstance(base, str) and cand == base:
            errs.append(f"{prefix}.observation_contract: candidate_arm and baseline_arm must differ")
        if oc.get("clock_metric") != "wall_time":
            errs.append(
                f"{prefix}.observation_contract.clock_metric: primary-cell timing forecast requires "
                f"'wall_time', got {oc.get('clock_metric')!r}"
            )
        if oc.get("consumer") not in CONSUMERS:
            errs.append(f"{prefix}.observation_contract.consumer: unknown consumer {oc.get('consumer')!r}")
        if oc.get("process_state") not in PROCESS_STATES:
            errs.append(f"{prefix}.observation_contract.process_state: unknown process_state {oc.get('process_state')!r}")

    # 2. Forecast & unit consistency
    fc = cell.get("forecast")
    if not isinstance(fc, dict):
        errs.append(f"{prefix}.forecast: must be an object")
    else:
        _check_keys(fc, FORECAST_KEYS, f"{prefix}.forecast", errs)
        if fc.get("quantity") != "wall_ratio":
            errs.append(f"{prefix}.forecast.quantity: must be 'wall_ratio', got {fc.get('quantity')!r}")
        if fc.get("unit") != "ratio_cand_over_base_wall":
            errs.append(
                f"{prefix}.forecast.unit: must be 'ratio_cand_over_base_wall', got {fc.get('unit')!r}"
            )
        vtype = fc.get("value_type")
        if vtype not in VALUE_TYPES:
            errs.append(f"{prefix}.forecast.value_type: unknown {vtype!r}")
        val = fc.get("value")
        if not _finite(val) or not 0.05 < val < 20.0:
            errs.append(f"{prefix}.forecast.value: must be a finite wall ratio in (0.05, 20.0)")
            val = None

        rlo = fc.get("range_lo")
        rhi = fc.get("range_hi")
        if (rlo is None) != (rhi is None):
            errs.append(f"{prefix}.forecast: range_lo and range_hi must both be set or both omitted")
        elif vtype == "range_mid" and rlo is None:
            errs.append(f"{prefix}.forecast: value_type='range_mid' requires range_lo and range_hi")
        elif rlo is not None:
            if not (_finite(rlo) and _finite(rhi) and 0.05 < rlo <= rhi < 20.0):
                errs.append(f"{prefix}.forecast: invalid range_lo/range_hi")
            elif val is not None:
                if not (rlo - 1e-9 <= val <= rhi + 1e-9):
                    errs.append(f"{prefix}.forecast: value {val} outside [{rlo}, {rhi}]")
                elif vtype == "range_mid" and abs(val - 0.5 * (rlo + rhi)) > RATIO_TOL:
                    errs.append(
                        f"{prefix}.forecast: value_type='range_mid' value {val} disagrees with "
                        f"midpoint {0.5 * (rlo + rhi):.6f}"
                    )

        parent_ms = fc.get("parent_wall_ms")
        parent_unit = fc.get("parent_wall_unit")
        f_ms = fc.get("forecast_wall_ms")
        d_wall_ms = fc.get("delta_wall_ms")
        d_pct = fc.get("delta_pct")
        aux_cpu = fc.get("auxiliary_cpu")
        st_crit = fc.get("single_thread_critical_path", False)
        if not isinstance(st_crit, bool):
            errs.append(f"{prefix}.forecast.single_thread_critical_path: must be boolean")
            st_crit = False

        if any(x is not None for x in (f_ms, d_wall_ms, aux_cpu)) and parent_ms is None:
            errs.append(f"{prefix}.forecast: parent_wall_ms required when wall/cpu ms deltas are given")
        if parent_ms is not None:
            if not _finite(parent_ms) or parent_ms <= 0:
                errs.append(f"{prefix}.forecast.parent_wall_ms: must be positive finite float")
                parent_ms = None
            if parent_unit != "wall_ms":
                errs.append(f"{prefix}.forecast.parent_wall_unit: must be 'wall_ms', got {parent_unit!r}")
        elif parent_unit is not None:
            errs.append(f"{prefix}.forecast.parent_wall_unit: set without parent_wall_ms")

        if f_ms is not None:
            if not _finite(f_ms) or f_ms <= 0:
                errs.append(f"{prefix}.forecast.forecast_wall_ms: must be positive finite float")
            elif parent_ms is not None and val is not None:
                implied = f_ms / parent_ms
                if abs(implied - val) > RATIO_TOL:
                    errs.append(
                        f"{prefix}.forecast: unit/algebra mismatch: forecast_wall_ms/parent_wall_ms "
                        f"= {implied:.6f} disagrees with value = {val:.6f}"
                    )

        if d_wall_ms is not None:
            if not _finite(d_wall_ms):
                errs.append(f"{prefix}.forecast.delta_wall_ms: must be finite float")
            elif parent_ms is not None and val is not None:
                implied = (parent_ms + d_wall_ms) / parent_ms
                if abs(implied - val) > RATIO_TOL:
                    errs.append(
                        f"{prefix}.forecast: unit/algebra mismatch: (parent_wall_ms + delta_wall_ms)/parent_wall_ms "
                        f"= {implied:.6f} disagrees with value = {val:.6f}"
                    )

        if d_pct is not None:
            if not _finite(d_pct):
                errs.append(f"{prefix}.forecast.delta_pct: must be finite float")
            elif val is not None:
                implied = 1.0 + d_pct / 100.0
                if abs(implied - val) > RATIO_TOL:
                    errs.append(
                        f"{prefix}.forecast: delta_pct ({d_pct:+.3f}%) implies ratio {implied:.6f}, "
                        f"disagrees with value = {val:.6f}"
                    )

        if aux_cpu is not None:
            if not isinstance(aux_cpu, dict):
                errs.append(f"{prefix}.forecast.auxiliary_cpu: must be an object")
            else:
                _check_keys(aux_cpu, AUX_CPU_KEYS, f"{prefix}.forecast.auxiliary_cpu", errs)
                d_cpu = aux_cpu.get("delta_cpu_ms")
                c_unit = aux_cpu.get("unit")
                c_threads = aux_cpu.get("threads")
                if not _finite(d_cpu):
                    errs.append(f"{prefix}.forecast.auxiliary_cpu.delta_cpu_ms: must be finite float")
                    d_cpu = None
                if c_unit != "aggregate_cpu_ms":
                    errs.append(
                        f"{prefix}.forecast.auxiliary_cpu.unit: must be 'aggregate_cpu_ms', got {c_unit!r}"
                    )
                if type(c_threads) is not int or c_threads < 1:
                    errs.append(f"{prefix}.forecast.auxiliary_cpu.threads: must be a positive int")
                elif threads is not None and c_threads != threads:
                    errs.append(
                        f"{prefix}.forecast.auxiliary_cpu.threads ({c_threads}) != "
                        f"observation_contract.threads ({threads})"
                    )
                # CPU-as-wall trap detector (catches #3814 settle-v6 H2 9.6x bug)
                if (
                    d_cpu is not None
                    and parent_ms is not None
                    and val is not None
                    and threads is not None
                    and threads > 1
                    and not st_crit
                ):
                    cpu_as_wall_ratio = (parent_ms + d_cpu) / parent_ms
                    if (
                        abs(d_cpu) >= 0.5
                        and abs(cpu_as_wall_ratio - 1.0) >= 0.005
                        and abs(val - cpu_as_wall_ratio) <= RATIO_TOL
                    ):
                        errs.append(
                            f"{prefix}.forecast: CPU_AS_WALL_UNIT_MISMATCH: value {val:.6f} equals "
                            f"(parent_wall_ms + aggregate delta_cpu_ms)/parent_wall_ms ({cpu_as_wall_ratio:.6f}) "
                            f"on a {threads}-thread cell; divide CPU delta by parallel wall factor or set "
                            f"single_thread_critical_path=true if genuinely serial"
                        )
                    if (
                        d_wall_ms is not None
                        and _finite(d_wall_ms)
                        and abs(d_cpu) >= 0.5
                        and threads >= 4
                        and abs(d_wall_ms - d_cpu) <= 0.05
                    ):
                        errs.append(
                            f"{prefix}.forecast: CPU_AS_WALL_UNIT_MISMATCH: delta_wall_ms ({d_wall_ms}) "
                            f"equals aggregate delta_cpu_ms ({d_cpu}) on a {threads}-thread cell; "
                            f"set single_thread_critical_path=true if genuinely serial"
                        )

        if fc.get("op_class") not in OP_CLASSES:
            errs.append(f"{prefix}.forecast.op_class: unknown {fc.get('op_class')!r}")
        if fc.get("evidence_tier") not in EVIDENCE_TIERS:
            errs.append(f"{prefix}.forecast.evidence_tier: unknown {fc.get('evidence_tier')!r}")

        adj = fc.get("model_adjustment")
        if not isinstance(adj, dict):
            errs.append(f"{prefix}.forecast.model_adjustment: must be an object")
        else:
            _check_keys(adj, ADJ_KEYS, f"{prefix}.forecast.model_adjustment", errs)
            _check_opt_str(adj, "note", f"{prefix}.forecast.model_adjustment", errs)
            kind = adj.get("kind")
            if kind not in ADJUSTMENT_KINDS:
                errs.append(f"{prefix}.forecast.model_adjustment.kind: unknown {kind!r}")
            elif kind == "none":
                if any(k in adj for k in ("factor", "raw_model_ratio", "raw_model_unit")):
                    errs.append(
                        f"{prefix}.forecast.model_adjustment: kind='none' must not set "
                        f"factor/raw_model_ratio/raw_model_unit"
                    )
            elif kind == "planning_scale":
                fac = adj.get("factor")
                raw = adj.get("raw_model_ratio")
                runit = adj.get("raw_model_unit")
                if not _finite(fac) or not 0.0 < fac < 1.0:
                    errs.append(f"{prefix}.forecast.model_adjustment.factor: must be in (0, 1)")
                if not _finite(raw) or not 0.05 < raw < 20.0:
                    errs.append(f"{prefix}.forecast.model_adjustment.raw_model_ratio: invalid ratio")
                if not isinstance(runit, str) or not runit.strip():
                    errs.append(f"{prefix}.forecast.model_adjustment.raw_model_unit: must be non-empty")
                if _finite(fac) and _finite(raw) and val is not None:
                    expected = 1.0 - fac * (1.0 - raw)
                    if abs(expected - val) > ADJUSTMENT_TOL:
                        errs.append(
                            f"{prefix}.forecast.model_adjustment: 1 - {fac}*(1 - {raw}) = {expected:.6f} "
                            f"disagrees with value {val:.6f}"
                        )

    # 3. Optional shadow/advisory guardrail risk note
    gr = cell.get("guardrail_risk")
    if gr is not None:
        if not isinstance(gr, dict):
            errs.append(f"{prefix}.guardrail_risk: must be an object")
        else:
            _check_keys(gr, RISK_KEYS, f"{prefix}.guardrail_risk", errs)
            _check_opt_str(gr, "note", f"{prefix}.guardrail_risk", errs)
            if gr.get("level") not in RISK_LEVELS:
                errs.append(f"{prefix}.guardrail_risk.level: unknown {gr.get('level')!r}")
            corps = gr.get("corpora")
            if not isinstance(corps, list) or not all(isinstance(c, str) and c for c in corps):
                errs.append(f"{prefix}.guardrail_risk.corpora: must be a list of corpus names")
            sd = gr.get("screen_digest")
            if sd is not None and (not isinstance(sd, str) or not SHA64.fullmatch(sd)):
                errs.append(f"{prefix}.guardrail_risk.screen_digest: must be a 64-hex SHA-256")


def _validate_against_plan(receipt: dict, plan: dict, errs: list[str]) -> None:
    if not isinstance(plan, dict) or not isinstance(receipt, dict):
        return
    if plan.get("investigation") and receipt.get("investigation") != plan.get("investigation"):
        errs.append(
            f"plan mismatch: receipt.investigation {receipt.get('investigation')!r} != "
            f"plan.investigation {plan.get('investigation')!r}"
        )
    if plan.get("purpose") and receipt.get("purpose") != plan.get("purpose"):
        errs.append(
            f"plan mismatch: receipt.purpose {receipt.get('purpose')!r} != plan.purpose {plan.get('purpose')!r}"
        )
    pins = receipt.get("pins")
    if isinstance(pins, dict):
        if isinstance(plan.get("roles"), dict) and pins.get("roles") != plan["roles"]:
            errs.append("plan mismatch: receipt.pins.roles != plan.roles")
        if isinstance(plan.get("compiler"), str) and pins.get("compiler") != plan["compiler"]:
            errs.append(
                f"plan mismatch: receipt.pins.compiler {pins.get('compiler')!r} != plan.compiler {plan['compiler']!r}"
            )
        if isinstance(plan.get("forecast_pin"), str) and pins.get("forecast_pin") != plan["forecast_pin"]:
            errs.append(
                f"plan mismatch: receipt.pins.forecast_pin {pins.get('forecast_pin')!r} != "
                f"plan.forecast_pin {plan['forecast_pin']!r}"
            )
        if isinstance(plan.get("sources"), dict) and isinstance(pins.get("sources"), dict):
            for spath, psha in plan["sources"].items():
                if spath in pins["sources"] and pins["sources"][spath] != psha:
                    errs.append(f"plan mismatch: pins.sources[{spath!r}] != plan.sources[{spath!r}]")

    measure = plan.get("measure")
    if not isinstance(measure, dict):
        return
    raw_arms = measure.get("arms")
    plan_arms = {_arm_base(a) for a in raw_arms if isinstance(a, str)} if isinstance(raw_arms, list) else set()
    raw_threads = measure.get("threads")
    plan_threads = set(raw_threads) if isinstance(raw_threads, list) else set()
    plan_files = measure.get("files") if isinstance(measure.get("files"), dict) else {}

    workloads = pins.get("workloads") if isinstance(pins, dict) and isinstance(pins.get("workloads"), dict) else {}
    if plan_files and workloads:
        for wid, spec in workloads.items():
            if not isinstance(spec, dict):
                continue
            p, sha = spec.get("path"), spec.get("sha256")
            if p not in plan_files:
                errs.append(f"plan mismatch: workload {wid!r} path {p!r} not pinned in plan.measure.files")
            elif plan_files[p] != sha:
                errs.append(
                    f"plan mismatch: workload {wid!r} sha256 {sha} != plan.measure.files[{p!r}] {plan_files[p]}"
                )

    raw_cells = receipt.get("primary_cells")
    if not isinstance(raw_cells, list):
        return
    for idx, cell in enumerate(raw_cells):
        oc = cell.get("observation_contract") if isinstance(cell, dict) else None
        if not isinstance(oc, dict):
            continue
        if plan_arms:
            for role in ("candidate_arm", "baseline_arm"):
                arm = oc.get(role)
                if isinstance(arm, str) and _arm_base(arm) not in plan_arms:
                    errs.append(
                        f"plan mismatch: primary_cells[{idx}].{role} {arm!r} not in plan.measure.arms"
                    )
        if plan_threads and oc.get("threads") not in plan_threads:
            errs.append(
                f"plan mismatch: primary_cells[{idx}].threads {oc.get('threads')!r} "
                f"not in plan.measure.threads {sorted(plan_threads)}"
            )


def validate_receipt(receipt, plan: dict | None = None) -> list[str]:
    """Return a list of validation error strings; [] when the forecast receipt is valid."""
    if not isinstance(receipt, dict):
        return ["forecast_receipt must be an object"]
    errs: list[str] = []
    _check_keys(receipt, TOP_KEYS, "forecast_receipt", errs)
    _check_opt_str(receipt, "note", "forecast_receipt", errs)
    schema = receipt.get("schema")
    if type(schema) is not int or schema != SCHEMA:
        errs.append(f"schema: expected integer {SCHEMA}, got {schema!r}")
    recipe = receipt.get("recipe")
    if not isinstance(recipe, str) or not RECIPE.fullmatch(recipe):
        errs.append(f"recipe: invalid recipe name {recipe!r}")
    inv = receipt.get("investigation")
    if not isinstance(inv, str) or not INVESTIGATION.fullmatch(inv):
        errs.append(f"investigation: invalid investigation id {inv!r}")
    if receipt.get("purpose") not in PURPOSES:
        errs.append(f"purpose: unknown purpose {receipt.get('purpose')!r}")

    profiles, workloads = _validate_pins(receipt.get("pins"), errs)
    _validate_chronology(receipt.get("chronology"), errs)

    cells = receipt.get("primary_cells")
    if not isinstance(cells, list) or not cells:
        errs.append("primary_cells: must be a non-empty list")
    else:
        seen_ids: set[str] = set()
        for i, cell in enumerate(cells):
            _validate_cell(cell, i, profiles, workloads, seen_ids, errs)

    if plan is not None:
        _validate_against_plan(receipt, plan, errs)
    return errs


def _git(cwd: str | pathlib.Path, *args: str) -> tuple[int, str]:
    p = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, check=False)
    return p.returncode, p.stdout.strip()


def check_chronology(
    receipt,
    started_receipt,
    plan: dict | None = None,
    cwd: str | pathlib.Path | None = None,
) -> dict:
    """Verify pre-measurement chronology of a forecast receipt against started.json.

    Checks:
    1. receipt.chronology.frozen_at_utc < started_receipt.started_at (strict).
    2. receipt.recipe == started_receipt.recipe.
    3. If `plan` is supplied and `started_receipt` carries a `registration` digest:
       - Computes canonical plan digest and verifies it equals `started_receipt["registration"]`.
       - Emits `"pass"` ONLY when `plan.get("forecast_receipt") == receipt` (cryptographic
         pre-measurement binding of the exact receipt).
       - If `plan` embeds a different `forecast_receipt`, fails closed (`"fail"`).
       - If `plan` is a historical plan without an embedded `forecast_receipt`, validates
         `receipt` against `plan` and reports `"unbound_plan_only"` rather than `"pass"`.
    4. If `cwd` is supplied and `frozen_commit` + `started_receipt["pin"]` are 40-hex SHAs:
       - Verifies git ancestry (`frozen_commit` is ancestor of or equal to `pin`) and
         committer timestamp <= `started_at`.
       - If either commit is absent from the object store, checks `git rev-parse
         --is-shallow-repository`: reports `"unverified_shallow"` ONLY in a shallow clone
         and fails closed (`"fail"`) in a full repository.
    """
    errors: list[str] = []
    checks: dict[str, str] = {}

    if not isinstance(receipt, dict):
        return {"ok": False, "errors": ["receipt must be an object"], "checks": checks}
    if not isinstance(started_receipt, dict):
        return {"ok": False, "errors": ["started_receipt must be an object"], "checks": checks}

    rec_name = receipt.get("recipe")
    st_name = started_receipt.get("recipe")
    if rec_name != st_name:
        errors.append(f"recipe mismatch: receipt {rec_name!r} != started.json {st_name!r}")
        checks["recipe_match"] = "fail"
    else:
        checks["recipe_match"] = "pass"

    chron = receipt.get("chronology")
    chron = chron if isinstance(chron, dict) else {}
    frozen = _ts(chron.get("frozen_at_utc"))
    started = _ts(started_receipt.get("started_at"))
    if frozen is None:
        errors.append("missing or invalid receipt.chronology.frozen_at_utc")
        checks["timestamp_order"] = "fail"
    elif started is None:
        errors.append("missing or invalid started_receipt.started_at")
        checks["timestamp_order"] = "fail"
    elif frozen >= started:
        errors.append(
            f"post-measurement forecast: frozen_at_utc ({chron['frozen_at_utc']}) "
            f">= started_at ({started_receipt['started_at']})"
        )
        checks["timestamp_order"] = "fail"
    else:
        checks["timestamp_order"] = "pass"

    st_reg = started_receipt.get("registration")
    if plan is not None and st_reg:
        if not isinstance(plan, dict):
            errors.append("plan must be an object")
            checks["registration_digest"] = "fail"
        else:
            plan_reg = hashlib.sha256(json.dumps(plan, sort_keys=True).encode()).hexdigest()
            if plan_reg != st_reg:
                errors.append(f"registration digest mismatch: plan {plan_reg[:16]} != started.json {st_reg[:16]}")
                checks["registration_digest"] = "fail"
            elif "forecast_receipt" in plan:
                if plan["forecast_receipt"] == receipt:
                    checks["registration_digest"] = "pass"
                else:
                    errors.append("receipt does not match plan['forecast_receipt'] bound by registration digest")
                    checks["registration_digest"] = "fail"
            else:
                plan_errs = validate_receipt(receipt, plan=plan)
                if plan_errs:
                    errors.extend(f"unbound receipt invalid against plan: {e}" for e in plan_errs)
                    checks["registration_digest"] = "fail"
                else:
                    checks["registration_digest"] = "unbound_plan_only"
    else:
        checks["registration_digest"] = "not_applicable"

    fc = chron.get("frozen_commit")
    pin = started_receipt.get("pin")
    if cwd is not None and fc and pin and SHA40.fullmatch(str(fc)) and SHA40.fullmatch(str(pin)):
        rc_fc, _ = _git(cwd, "cat-file", "-e", f"{fc}^{{commit}}")
        rc_pin, _ = _git(cwd, "cat-file", "-e", f"{pin}^{{commit}}")
        if rc_fc != 0 or rc_pin != 0:
            rc_sh, is_shallow = _git(cwd, "rev-parse", "--is-shallow-repository")
            if rc_sh == 0 and is_shallow == "true":
                checks["git_ancestry"] = "unverified_shallow"
                checks["git_commit_time"] = "unverified_shallow"
            else:
                missing = []
                if rc_fc != 0:
                    missing.append(f"frozen_commit {fc[:12]}")
                if rc_pin != 0:
                    missing.append(f"started pin {pin[:12]}")
                errors.append(f"commit not found in full repository: {', '.join(missing)}")
                checks["git_ancestry"] = "fail"
                checks["git_commit_time"] = "fail"
        else:
            rc_anc, _ = _git(cwd, "merge-base", "--is-ancestor", fc, pin)
            if rc_anc != 0:
                errors.append(f"git chronology failure: frozen_commit {fc[:12]} is not an ancestor of pin {pin[:12]}")
                checks["git_ancestry"] = "fail"
            else:
                checks["git_ancestry"] = "pass"
            rc_ct, ct_out = _git(cwd, "show", "-s", "--format=%cI", fc)
            if rc_ct == 0 and ct_out and started is not None:
                try:
                    ct_dt = dt.datetime.fromisoformat(ct_out.replace("Z", "+00:00")).astimezone(dt.timezone.utc)
                    if ct_dt > started:
                        errors.append(f"git committer time {ct_out} > started_at {started_receipt['started_at']}")
                        checks["git_commit_time"] = "fail"
                    else:
                        checks["git_commit_time"] = "pass"
                except ValueError:
                    checks["git_commit_time"] = "unparsed"
            else:
                checks["git_commit_time"] = "unavailable"
    else:
        checks["git_ancestry"] = "not_checked"
        checks["git_commit_time"] = "not_checked"

    return {"ok": not errors, "errors": errors, "checks": checks}


# ---------------------------------------------------------------------------
# Archived recipe extractors (derived from actual registered mibz2 recipes)
# ---------------------------------------------------------------------------

WIKIDATA_X1_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"


def extract_atlas_prediction(
    prediction_path: str | pathlib.Path,
    *,
    candidate_sha: str,
    baseline_sha: str,
    forecast_pin: str,
    frozen_at_utc: str,
    compiler: str = "rustc 1.99.1 (58cf8f9c3 2026-10-13)",
    repo_root: str | pathlib.Path | None = None,
) -> dict:
    """Extract a validated primary-cell forecast receipt from
    research/explorations/atlas-hill-climb-2026-12-20/i9/prediction.json.

    Preserves exact wall_ms / parent_wall_ms ratios and isolates 10T aggregate
    delta_cpu_x4_ms into `auxiliary_cpu` so CPU ms can never be misread as wall ms.
    """
    p = pathlib.Path(prediction_path)
    raw = json.loads(p.read_text())
    src_sha = hashlib.sha256(p.read_bytes()).hexdigest()
    src_rel = _portable_rel(p, pathlib.Path(repo_root) if repo_root else None)
    arms_map = raw["arms"]
    parents = raw["parents"]
    cells = []
    for pair_key, builds in raw["predictions"].items():
        if "_vs_" not in pair_key:
            continue  # skip diagnostic-only ref rows (d1_only_ref, d9_only_ref)
        cand_arm, base_arm = pair_key.split("_vs_", 1)
        if base_arm not in parents:
            continue
        is_bundle = cand_arm.endswith("_atlas")
        for layout in ("default", "jcc32"):
            entry = builds[layout]
            parent_ms = float(parents[base_arm]["measured_i9_wall_ms"][layout])
            wall_ms = float(entry["wall_ms"])
            delta_pct = float(entry["delta_pct"])
            ratio = round(wall_ms / parent_ms, 6)
            delta_wall_ms = round(wall_ms - parent_ms, 4)
            cells.append(
                {
                    "cell_id": f"{pair_key}/{layout}",
                    "observation_contract": {
                        "workload": "wikidata_x4",
                        "api": "par_fused_10t",
                        "threads": 10,
                        "placement": "unpinned",
                        "build_layout": layout,
                        "candidate_arm": cand_arm,
                        "baseline_arm": base_arm,
                        "clock_metric": "wall_time",
                        "consumer": "sink",
                        "process_state": "warm",
                    },
                    "forecast": {
                        "quantity": "wall_ratio",
                        "unit": "ratio_cand_over_base_wall",
                        "value_type": "point",
                        "value": ratio,
                        "parent_wall_ms": parent_ms,
                        "parent_wall_unit": "wall_ms",
                        "forecast_wall_ms": wall_ms,
                        "delta_wall_ms": delta_wall_ms,
                        "delta_pct": delta_pct,
                        "auxiliary_cpu": {
                            "delta_cpu_ms": float(entry["delta_cpu_x4_ms"]),
                            "unit": "aggregate_cpu_ms",
                            "threads": 10,
                        },
                        "op_class": "recombined" if is_bundle else "new",
                        "evidence_tier": "vm_or_kernel",
                        "model_adjustment": {"kind": "none"},
                    },
                }
            )
    return {
        "schema": SCHEMA,
        "recipe": raw["recipe"],
        "investigation": raw["claim"],
        "purpose": "comparative-development",
        "pins": {
            "roles": {"candidate": candidate_sha, "baseline": baseline_sha},
            "forecast_pin": forecast_pin,
            "compiler": compiler,
            "build_profiles": {
                "default": {"features": sorted({f for v in arms_map.values() for f in v.split(",")}), "rustflags": ""},
                "jcc32": {
                    "features": sorted({f for v in arms_map.values() for f in v.split(",")}),
                    "rustflags": "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp",
                },
            },
            "workloads": {
                "wikidata_x4": {
                    "path": "corpora/wikidata.bz2",
                    "sha256": WIKIDATA_X1_SHA,
                    "repetitions": 4,
                    "out_bytes": 838800784,
                }
            },
            "sources": {src_rel: src_sha},
        },
        "chronology": {"frozen_at_utc": frozen_at_utc, "frozen_commit": forecast_pin},
        "primary_cells": cells,
        "note": f"Extracted from {src_rel}; preserves exact wall ratios and isolates 10T aggregate delta_cpu_x4_ms.",
    }


def extract_cooperative_plan(
    plan_path: str | pathlib.Path,
    *,
    frozen_at_utc: str,
    frozen_commit: str | None = None,
    raw_model_ratios: dict[str, tuple[float, str]] | None = None,
    repo_root: str | pathlib.Path | None = None,
) -> dict:
    """Extract a validated primary-cell forecast receipt from an archived schema-2
    cooperative plan JSON (bench-retained-rank-i9, bench-width-queue-i9,
    bench-strip-constructor-lb64-i9, bench-factorial-v5-i9, bench-inmem-lifecycle-i9).
    """
    p = pathlib.Path(plan_path)
    plan = json.loads(p.read_text())
    recipe = p.stem
    roles = dict(plan["roles"])
    fpin = plan.get("forecast_pin") or frozen_commit or roles["candidate"]
    compiler = plan.get("compiler", "rustc 1.99.1 (58cf8f9c3 2026-10-13)")
    jcc32_flags = plan.get(
        "jcc32",
        "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp",
    )
    mfiles = (plan.get("measure") or {}).get("files") or {}
    mthreads = (plan.get("measure") or {}).get("threads") or [10]
    margs = (plan.get("measure") or {}).get("args") or []
    placement = "unpinned" if "--unpinned" in margs else ("spread" if "--spread" in margs else "pinned")
    pred = plan.get("prediction") or {}
    resolved = p.resolve()
    if repo_root is not None:
        root = pathlib.Path(repo_root)
    else:
        root = next((par for par in resolved.parents if (par / ".git").exists()), resolved.parent)
    src_rel = _portable_rel(p, root)

    # Build workload pins from measure.files
    workloads: dict[str, dict] = {}
    for fpath, sha in mfiles.items():
        stem = pathlib.Path(fpath).stem.replace("-", "_")
        wid = "wikidata_x4" if "wikidata_x4" in stem or (stem == "wikidata" and "wikidata_x4" not in workloads) else stem
        if wid in workloads:
            wid = stem
        spec: dict = {"path": fpath, "sha256": sha}
        if wid == "wikidata_x4" and fpath == "corpora/wikidata.bz2":
            spec["repetitions"] = 4
        workloads[wid] = spec
    if not workloads:
        workloads["wikidata_x4"] = {"path": "corpora/wikidata.bz2", "sha256": WIKIDATA_X1_SHA, "repetitions": 4}

    profiles: dict[str, dict] = {
        "default": {"features": [], "rustflags": ""},
        "jcc32": {"features": [], "rustflags": jcc32_flags},
    }
    cells: list[dict] = []

    # Pattern A: retained-rank / width-queue (default & jcc32 dicts with wall_ratio)
    if isinstance(pred.get("default"), dict) and "wall_ratio" in pred["default"]:
        arms = [_arm_base(a) for a in plan["measure"]["arms"]]
        cand_d = next(a for a in arms if not a.startswith("base") and not a.endswith("32"))
        base_d = next(a for a in arms if a.startswith("base") and not a.endswith("32"))
        cand_j = next(a for a in arms if not a.startswith("base") and a.endswith("32"))
        base_j = next(a for a in arms if a.startswith("base") and a.endswith("32"))
        arm_pair = {"default": (cand_d, base_d), "jcc32": (cand_j, base_j)}
        wid = next(iter(workloads))
        for layout in ("default", "jcc32"):
            entry = pred[layout]
            ratio = float(entry["wall_ratio"])
            parent_ms = float(entry.get("split_measured_ms") or entry["split_conditional_ms"])
            wall_ms = float(entry.get("wall_x4_ms") or entry["conditional_wall_x4_ms"])
            d_wall = float(entry["planner_delta_wall_x4_ms"])
            cand_arm, base_arm = arm_pair[layout]
            cells.append(
                {
                    "cell_id": f"{cand_arm}_vs_{base_arm}/{layout}",
                    "observation_contract": {
                        "workload": wid,
                        "api": "par_fused_10t",
                        "threads": mthreads[0],
                        "placement": placement,
                        "build_layout": layout,
                        "candidate_arm": cand_arm,
                        "baseline_arm": base_arm,
                        "clock_metric": "wall_time",
                        "consumer": "sink",
                        "process_state": "warm",
                    },
                    "forecast": {
                        "quantity": "wall_ratio",
                        "unit": "ratio_cand_over_base_wall",
                        "value_type": "point",
                        "value": ratio,
                        "parent_wall_ms": parent_ms,
                        "parent_wall_unit": "wall_ms",
                        "forecast_wall_ms": wall_ms,
                        "delta_wall_ms": d_wall,
                        "op_class": "new",
                        "evidence_tier": "vm_or_kernel",
                        "model_adjustment": {"kind": "none"},
                    },
                }
            )

    # Pattern B: strip-constructor-lb64-i9 (pair_key -> [D, J] list with 60% planning scale)
    elif isinstance(pred.get("h81/stock"), list):
        basis = str(pred.get("basis", ""))
        scale_match = re.search(r"(\d+)%", basis)
        scale_factor = int(scale_match.group(1)) / 100.0 if scale_match else None
        raw_map = raw_model_ratios or {}
        for pair_key in ("h81/stock", "b2v9/stock", "lb64/b2v9", "lb64/stock"):
            if pair_key not in pred:
                continue
            cand_stem, base_stem = pair_key.split("/", 1)
            vals = pred[pair_key]
            for layout, suffix, val in (("default", "D", float(vals[0])), ("jcc32", "J", float(vals[1]))):
                cid = f"{cand_stem}_vs_{base_stem}/{layout}"
                adj: dict = {"kind": "none"}
                if scale_factor is not None and cid in raw_map:
                    raw_r, raw_u = raw_map[cid]
                    adj = {
                        "kind": "planning_scale",
                        "factor": scale_factor,
                        "raw_model_ratio": raw_r,
                        "raw_model_unit": raw_u,
                        "note": basis,
                    }
                cells.append(
                    {
                        "cell_id": cid,
                        "observation_contract": {
                            "workload": "wikidata_x4",
                            "api": "decode_parallel",
                            "threads": 10,
                            "placement": placement,
                            "build_layout": layout,
                            "candidate_arm": f"{cand_stem}-{suffix}",
                            "baseline_arm": f"{base_stem}-{suffix}",
                            "clock_metric": "wall_time",
                            "consumer": "whole_output",
                            "process_state": "fresh",
                        },
                        "forecast": {
                            "quantity": "wall_ratio",
                            "unit": "ratio_cand_over_base_wall",
                            "value_type": "point",
                            "value": val,
                            "op_class": "new",
                            "evidence_tier": "count_or_sim",
                            "model_adjustment": adj,
                        },
                    }
                )

    # Pattern C: factorial-v5 (companion prediction.json pinned in sources)
    elif any(k.endswith("v5/prediction.json") for k in (plan.get("sources") or {})):
        pred_rel = next(k for k in plan["sources"] if k.endswith("v5/prediction.json"))
        v5 = json.loads((root / pred_rel).read_text())
        factor_feats = sorted(v5.get("factors", {}).values())
        profiles["default"]["features"] = factor_feats
        profiles["jcc32"]["features"] = factor_feats
        wid = next(iter(workloads))
        for layout, prefix in (("default", "d"), ("jcc32", "j")):
            p_entry = v5["predictions"][layout]
            parent_ms = float(p_entry["i9_base_ms"])
            wall_ms = float(p_entry["arm15_emp_i9_ovlp_ms"])
            ratio = float(p_entry["arm15_emp_i9_ovlp_ratio"])
            cells.append(
                {
                    "cell_id": f"arm15_RBSM_vs_arm00_BASE/{layout}",
                    "observation_contract": {
                        "workload": wid,
                        "api": "par_fused_10t",
                        "threads": 10,
                        "placement": placement,
                        "build_layout": layout,
                        "candidate_arm": f"{prefix}_arm15_RBSM",
                        "baseline_arm": f"{prefix}_arm00_BASE",
                        "clock_metric": "wall_time",
                        "consumer": "sink",
                        "process_state": "warm",
                    },
                    "forecast": {
                        "quantity": "wall_ratio",
                        "unit": "ratio_cand_over_base_wall",
                        "value_type": "point",
                        "value": ratio,
                        "parent_wall_ms": parent_ms,
                        "parent_wall_unit": "wall_ms",
                        "forecast_wall_ms": wall_ms,
                        "delta_wall_ms": round(wall_ms - parent_ms, 4),
                        "op_class": "recombined",
                        "evidence_tier": "prior_i9_component",
                        "model_adjustment": {"kind": "none"},
                    },
                }
            )

    # Pattern D: inmem-lifecycle (flat keys like "wikidata-x4 10T ends": 0.996)
    elif "wikidata-x4 10T ends" in pred:
        for layout, suffix in (("default", "D"), ("jcc32", "J")):
            cells.append(
                {
                    "cell_id": f"wikidata_x4_10t_ends/{layout}",
                    "observation_contract": {
                        "workload": "wikidata_x4",
                        "api": "bz_reader_in_memory",
                        "threads": 10,
                        "placement": placement,
                        "build_layout": layout,
                        "candidate_arm": f"cand-{suffix}.public.ends.fresh.own",
                        "baseline_arm": f"stock-{suffix}.public.ends.fresh.own",
                        "clock_metric": "wall_time",
                        "consumer": "ends",
                        "process_state": "fresh",
                    },
                    "forecast": {
                        "quantity": "wall_ratio",
                        "unit": "ratio_cand_over_base_wall",
                        "value_type": "point",
                        "value": float(pred["wikidata-x4 10T ends"]),
                        "op_class": "new",
                        "evidence_tier": "count_or_sim",
                        "model_adjustment": {"kind": "none"},
                    },
                }
            )
    else:
        raise ValueError(f"unsupported archived cooperative prediction layout in {src_rel}")

    chron: dict = {"frozen_at_utc": frozen_at_utc}
    if frozen_commit:
        chron["frozen_commit"] = frozen_commit
    return {
        "schema": SCHEMA,
        "recipe": recipe,
        "investigation": plan["investigation"],
        "purpose": plan["purpose"],
        "pins": {
            "roles": roles,
            "forecast_pin": fpin,
            "compiler": compiler,
            "build_profiles": profiles,
            "workloads": workloads,
            "sources": dict(plan.get("sources") or {}),
        },
        "chronology": chron,
        "primary_cells": cells,
        "note": f"Extracted from {src_rel}; preserves registered forecast values unchanged.",
    }


def extract_timing_predictions_json(
    prediction_path: str | pathlib.Path,
    *,
    recipe: str,
    candidate_sha: str,
    baseline_sha: str,
    forecast_pin: str,
    frozen_at_utc: str,
    op_class: str,
    evidence_tier: str,
    include_pred_ms: bool = True,
    repo_root: str | pathlib.Path | None = None,
) -> dict:
    """Extract a validated primary-cell forecast receipt from archived
    `timing_predictions` JSONs (e.g. retained-rank-stack and factorial confirm)."""
    p = pathlib.Path(prediction_path)
    raw = json.loads(p.read_text())
    src_sha = hashlib.sha256(p.read_bytes()).hexdigest()
    src_rel = _portable_rel(p, pathlib.Path(repo_root) if repo_root else None)
    cand_feats = [f.strip() for f in raw.get("candidate_features", "").split(",") if f.strip()]
    cells = []
    for layout in ("default", "jcc32"):
        entry = raw["timing_predictions"][layout]["wikidata_x4_10t"]
        parent_ms = float(entry["base_ms"])
        pred_ms = float(entry["pred_ms"])
        ratio = float(entry["pred_ratio"])
        fc_obj: dict = {
            "quantity": "wall_ratio",
            "unit": "ratio_cand_over_base_wall",
            "value_type": "point",
            "value": ratio,
            "parent_wall_ms": parent_ms,
            "parent_wall_unit": "wall_ms",
            "op_class": op_class,
            "evidence_tier": evidence_tier,
            "model_adjustment": {"kind": "none"},
        }
        if include_pred_ms:
            fc_obj["forecast_wall_ms"] = pred_ms
            fc_obj["delta_wall_ms"] = round(pred_ms - parent_ms, 4)
        cells.append(
            {
                "cell_id": f"{raw['candidate']}_wikidata_x4_10t/{layout}",
                "observation_contract": {
                    "workload": "wikidata_x4",
                    "api": "par_fused_10t",
                    "threads": 10,
                    "placement": "unpinned",
                    "build_layout": layout,
                    "candidate_arm": raw["candidate"],
                    "baseline_arm": "baseline",
                    "clock_metric": "wall_time",
                    "consumer": "sink",
                    "process_state": "warm",
                },
                "forecast": fc_obj,
            }
        )
    return {
        "schema": SCHEMA,
        "recipe": recipe,
        "investigation": raw["investigation"],
        "purpose": "transfer-confirmation" if op_class == "repeat_same_arm" else "comparative-development",
        "pins": {
            "roles": {"candidate": candidate_sha, "baseline": baseline_sha},
            "forecast_pin": forecast_pin,
            "compiler": raw.get("compiler", "rustc 1.99.1 (58cf8f9c3 2026-10-13)"),
            "build_profiles": {
                "default": {"features": cand_feats, "rustflags": ""},
                "jcc32": {
                    "features": cand_feats,
                    "rustflags": "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp",
                },
            },
            "workloads": {
                "wikidata_x4": {
                    "path": "corpora/wikidata.bz2",
                    "sha256": WIKIDATA_X1_SHA,
                    "repetitions": 4,
                    "out_bytes": 838800784,
                }
            },
            "sources": {src_rel: src_sha},
        },
        "chronology": {"frozen_at_utc": frozen_at_utc, "frozen_commit": forecast_pin},
        "primary_cells": cells,
        "note": f"Extracted from {src_rel}; op_class={op_class}.",
    }


def _cli(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Validate and audit primary-cell forecast receipts.")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_val = sub.add_parser("validate", help="Validate a forecast receipt JSON (optionally against a cooperative plan).")
    p_val.add_argument("receipt", help="Path to forecast receipt JSON (or cooperative plan with embedded forecast_receipt).")
    p_val.add_argument("--plan", help="Optional path to bench/cooperative/<recipe>.json plan.")

    p_chr = sub.add_parser("chronology", help="Check pre-measurement chronology against started.json.")
    p_chr.add_argument("receipt", help="Path to forecast receipt JSON.")
    p_chr.add_argument("--started", required=True, help="Path to origin/evidence started.json.")
    p_chr.add_argument("--plan", help="Optional path to bench/cooperative/<recipe>.json plan.")
    p_chr.add_argument("--repo", help="Optional git repository root for commit ancestry checks.")

    p_ext = sub.add_parser("extract", help="Extract a forecast receipt from an archived cooperative plan JSON.")
    p_ext.add_argument("plan", help="Path to archived bench/cooperative/<recipe>.json.")
    p_ext.add_argument("--frozen-at", required=True, help="Pre-measurement freeze timestamp YYYY-MM-DDTHH:MM:SSZ.")
    p_ext.add_argument("--frozen-commit", help="Optional 40-hex commit SHA.")
    p_ext.add_argument("--out", help="Output path (default: stdout).")

    args = ap.parse_args(argv)
    if args.cmd == "validate":
        data = json.loads(pathlib.Path(args.receipt).read_text())
        plan = json.loads(pathlib.Path(args.plan).read_text()) if args.plan else None
        if "forecast_receipt" in data and plan is None:
            plan = data
            data = data["forecast_receipt"]
        errs = validate_receipt(data, plan=plan)
        if errs:
            for e in errs:
                print(f"ERROR: {e}", file=sys.stderr)
            return 1
        print(f"OK {data['recipe']} ({len(data['primary_cells'])} cells, digest={receipt_digest(data)[:16]})")
        return 0

    if args.cmd == "chronology":
        rec = json.loads(pathlib.Path(args.receipt).read_text())
        started = json.loads(pathlib.Path(args.started).read_text())
        plan = json.loads(pathlib.Path(args.plan).read_text()) if args.plan else None
        res = check_chronology(rec, started, plan=plan, cwd=args.repo)
        print(json.dumps(res, indent=2, sort_keys=True))
        return 0 if res["ok"] else 1

    if args.cmd == "extract":
        rec = extract_cooperative_plan(
            args.plan,
            frozen_at_utc=args.frozen_at,
            frozen_commit=args.frozen_commit,
        )
        plan = json.loads(pathlib.Path(args.plan).read_text())
        errs = validate_receipt(rec, plan=plan)
        if errs:
            for e in errs:
                print(f"ERROR: {e}", file=sys.stderr)
            return 1
        text = json.dumps(rec, indent=2) + "\n"
        if args.out:
            pathlib.Path(args.out).write_text(text)
        else:
            sys.stdout.write(text)
        return 0
    return 2


if __name__ == "__main__":
    raise SystemExit(_cli())
