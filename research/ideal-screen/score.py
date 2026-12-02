#!/usr/bin/env python3
"""Score and validate a paired five-factor (S/C/M/R/D) or legacy four-factor (S/M/R/D) screen.

Enforces the frozen VOID and control checks from renewal-s5-registration.md (and legacy
renewal-s4-registration.md), computes paired contrasts directly via
frontier/tools/model_pressure.contrasts, reports construction edge-copy handover and
cold-store walk diagnostics, and optionally emits a receipt candidate only when every
hardware and control gate passes.

Usage:
    python3 research/ideal-screen/score.py --dir RUN_DIR [--require-i9] [--json]
"""

from __future__ import annotations

import argparse
import itertools
import json
import math
import re
import statistics
import sys
from pathlib import Path, PurePosixPath
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
TOOLS_DIR = ROOT / "frontier" / "tools"
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import model_pressure as mp  # type: ignore[import-not-found]

FACTORS_5 = ["S", "C", "M", "R", "D"]
FACTORS_4 = ["S", "M", "R", "D"]
FACTORS = list(FACTORS_5)


def _arms_for(factors: list[str]) -> tuple[str, ...]:
    return tuple(
        "".join(parts) or "none"
        for size in (0, 1, 2)
        for parts in itertools.combinations(factors, size)
    )


ARMS_5 = _arms_for(FACTORS_5)
ARMS_4 = _arms_for(FACTORS_4)
ARMS = ARMS_5
REAL_CONTROL_ARM = "real-default"
PLAN_KEYS = ("threads", "window", "lazy", "service", "pipelined")
SHA256 = re.compile(r"[0-9a-f]{64}\Z")

C_RECORD_KEYS = ("admitted", "refused", "walk_lanes", "walk_fallback")
C_TIMED_KEYS = (
    "constructed",
    "replayed",
    "refused_replayed",
    "construct_admitted",
    "construct_refused",
    "construct_admitted_ns",
    "construct_refused_ns",
    "walk_lanes",
    "walk_fallback",
    "walk_ns",
    "walk_lanes_ns",
    "walk_fallback_ns",
    "replay_lanes",
    "replay_fallback",
    "replay_edge_copy_ns",
    "replay_edge_copy_bytes",
    "replay_walk_ns",
)

MIN_ROUNDS_GENERIC = 8
MIN_ROUNDS_I9 = 12
MAX_BROKEN_PIN_RATE = 0.10
MAX_CONTROL_DRIFT_LOG = math.log(1.05)  # 5% symmetric bound on none / real-default
MAX_CLOCK_RATIO_SPREAD = 0.05  # 5% cycles/ref-cycles spread across arms
MIN_PERF_ENABLED_PCT = 99.9
EDGE_COPY_WARN_RATIO = 0.05  # 5% reported handover diagnostic threshold


def _arm_factors(arm: str, factors: list[str]) -> list[str]:
    return [] if arm == "none" else [f for f in factors if f in arm]


def _is_nonneg_int(val: Any) -> bool:
    return type(val) is int and val >= 0


def _valid_int_dict(obj: Any, keys: tuple[str, ...]) -> bool:
    return isinstance(obj, dict) and all(_is_nonneg_int(obj.get(k)) for k in keys)


def _norm_perf_event(name: str) -> str:
    """Normalize perf stat event names (stripping PMU prefixes like cpu_core/.../ and :u/:k)."""
    ev = name.strip()
    if "/" in ev:
        parts = ev.split("/", 2)
        if len(parts) >= 2 and parts[1]:
            ev = parts[1]
    ev = ev.split(":", 1)[0].strip().lower()
    return ev


def evaluate_run(
    plan: dict[str, Any],
    raw_rows: list[dict[str, Any]],
    *,
    require_i9: bool = False,
    min_rounds: int | None = None,
) -> dict[str, Any]:
    """Validate controls and score contrasts for one completed cell."""
    void_reasons: list[str] = []
    warnings: list[str] = []

    raw_factors = plan.get("factors", FACTORS_5)
    if raw_factors == FACTORS_5:
        factors = list(FACTORS_5)
        screen_arms = ARMS_5
        has_c = True
    elif raw_factors == FACTORS_4:
        factors = list(FACTORS_4)
        screen_arms = ARMS_4
        has_c = False
    else:
        factors = list(FACTORS_5)
        screen_arms = ARMS_5
        has_c = True
        void_reasons.append(f"unsupported plan factors: {raw_factors!r}")

    expected_rounds = int(plan.get("rounds", MIN_ROUNDS_GENERIC))
    round_floor = MIN_ROUNDS_I9 if require_i9 else MIN_ROUNDS_GENERIC
    eff_min_rounds = max(round_floor, expected_rounds if min_rounds is None else min_rounds)
    expected_hash = plan.get("expected_output_sha256")
    expected_hash_ok = isinstance(expected_hash, str) and bool(SHA256.fullmatch(expected_hash))
    if not expected_hash_ok:
        void_reasons.append(
            f"missing or invalid expected_output_sha256 in plan.json: {expected_hash!r}"
        )
    settle_s = float(plan.get("settle_s", 0.0))
    if settle_s < 0.0 or (0.0 < settle_s < 1.0):
        void_reasons.append(f"invalid settle_s={settle_s} inside HWP hysteresis window (0, 1.0)")

    cpu_model = str((plan.get("host") or {}).get("cpu_model") or "")
    is_i9 = "i9-10900K" in cpu_model
    if require_i9 and not is_i9:
        void_reasons.append(f"hardware mismatch: expected i9-10900K, got {cpu_model!r}")

    git_info = plan.get("git") or {}
    head_sha = git_info.get("head")
    perf_fp = git_info.get("performance_fingerprint")
    head_ok = isinstance(head_sha, str) and bool(mp.SHA.fullmatch(head_sha))
    fp_ok = isinstance(perf_fp, str) and bool(SHA256.fullmatch(perf_fp))
    clean_tree = git_info.get("dirty") is False
    if require_i9:
        if not clean_tree:
            void_reasons.append(
                f"dirty or unverified working tree (dirty={git_info.get('dirty')!r})"
            )
        if not head_ok or not fp_ok:
            void_reasons.append("missing or invalid git head SHA or performance_fingerprint")

    screen_rows = [r for r in raw_rows if r.get("arm") in screen_arms]
    ctrl_rows = [r for r in raw_rows if r.get("arm") == REAL_CONTROL_ARM]
    unknown_arms = sorted(
        {
            str(r.get("arm"))
            for r in raw_rows
            if r.get("arm") not in (*screen_arms, REAL_CONTROL_ARM)
        }
    )
    if unknown_arms:
        void_reasons.append(f"unexpected arm names in raw_runs: {unknown_arms}")

    # 1. Termination and output parity across all rows (including real-default)
    failed_rows = [r for r in raw_rows if r.get("termination") != "success"]
    if failed_rows:
        void_reasons.append(f"{len(failed_rows)} failed/timed-out row(s)")

    hashes = {(r.get("hash"), r.get("out")) for r in raw_rows if r.get("termination") == "success"}
    if not hashes:
        void_reasons.append("no successful rows")
    elif len(hashes) != 1:
        void_reasons.append(f"output parity mismatch across rows: {sorted(map(str, hashes))}")
    else:
        observed_hash, observed_out = next(iter(hashes))
        if expected_hash_ok and observed_hash != expected_hash:
            void_reasons.append(
                f"output SHA-256 {observed_hash} differs from frozen expected {expected_hash}"
            )
        if not isinstance(observed_out, int) or observed_out <= 0:
            void_reasons.append(f"invalid output byte count: {observed_out!r}")

    # 2. Plan invariance across all screen and real-default arms
    plans = {
        tuple(r.get(k) for k in PLAN_KEYS) for r in raw_rows if r.get("termination") == "success"
    }
    observed_plan = None
    if len(plans) == 1:
        observed_plan = dict(zip(PLAN_KEYS, next(iter(plans)), strict=True))
    elif len(plans) > 1:
        void_reasons.append(f"decoder plan drifted across arms/rounds: {sorted(plans)}")

    # 3. Removed-work, consumer-faithful C lanes, and lock-free replay checks on screen arms
    oracle_check_ok = True
    lock_free_ok = True
    pin_checked = 0
    pin_broken = 0
    scanner_cpu = (plan.get("placement") or {}).get("scanner_cpu")
    store_bytes_seen: set[tuple[int, ...]] = set()
    store_distinct_seen: set[tuple[int, ...]] = set()
    c_record_seen: set[tuple[int, int, int, int]] = set()

    for r in screen_rows:
        if r.get("termination") != "success":
            oracle_check_ok = False
            continue
        arm = str(r["arm"])
        blocks = r.get("blocks")
        out_bytes = r.get("out")
        smr = r.get("real_replay_smr")
        if not isinstance(blocks, int) or blocks <= 0 or not isinstance(smr, list) or len(smr) != 3:
            oracle_check_ok = False
            void_reasons.append(
                f"missing/invalid blocks or real_replay_smr on round {r.get('round')} arm {arm}"
            )
            continue
        for idx, part in enumerate(("S", "M", "R")):
            want = [0, blocks] if part in arm else [blocks, 0]
            if smr[idx] != want:
                oracle_check_ok = False
                void_reasons.append(
                    f"removed-work violation on round {r.get('round')} arm {arm} part {part}: "
                    f"got {smr[idx]}, expected {want}"
                )
        want_copied = 0 if "D" in arm else out_bytes
        want_discard = out_bytes if "D" in arm else 0
        if r.get("copied_bytes") != want_copied or r.get("discarded_bytes") != want_discard:
            oracle_check_ok = False
            void_reasons.append(
                f"delivery accounting violation on round {r.get('round')} arm {arm}: "
                f"copied={r.get('copied_bytes')}, discarded={r.get('discarded_bytes')}"
            )

        if has_c:
            c_rec = r.get("c_record")
            c_timed = r.get("c_timed")
            if not _valid_int_dict(c_rec, C_RECORD_KEYS) or not _valid_int_dict(
                c_timed, C_TIMED_KEYS
            ):
                oracle_check_ok = False
                void_reasons.append(
                    f"missing/invalid c_record or c_timed on round {r.get('round')} arm {arm}"
                )
            else:
                assert isinstance(c_rec, dict) and isinstance(c_timed, dict)
                rec_adm = c_rec["admitted"]
                rec_ref = c_rec["refused"]
                rec_lanes = c_rec["walk_lanes"]
                rec_fb = c_rec["walk_fallback"]
                c_record_seen.add((rec_adm, rec_ref, rec_lanes, rec_fb))
                if rec_adm <= 0:
                    oracle_check_ok = False
                    void_reasons.append(
                        f"vacuous C arm (zero Open-admitted blocks) on round {r.get('round')} arm {arm}"
                    )
                if rec_adm != rec_lanes + rec_fb:
                    oracle_check_ok = False
                    void_reasons.append(
                        f"c_record walk total mismatch on round {r.get('round')} arm {arm}: "
                        f"admitted={rec_adm}, lanes={rec_lanes}, fallback={rec_fb}"
                    )
                if require_i9 and rec_lanes <= 0:
                    oracle_check_ok = False
                    void_reasons.append(
                        f"zero four-lane walks recorded on i9 round {r.get('round')} arm {arm}"
                    )
                if "C" in arm:
                    if (
                        c_timed["constructed"] != 0
                        or c_timed["construct_admitted"] != 0
                        or c_timed["construct_refused"] != 0
                        or c_timed["construct_admitted_ns"] != 0
                        or c_timed["construct_refused_ns"] != 0
                        or c_timed["walk_lanes"] != 0
                        or c_timed["walk_fallback"] != 0
                        or c_timed["walk_ns"] != 0
                        or c_timed["walk_lanes_ns"] != 0
                        or c_timed["walk_fallback_ns"] != 0
                    ):
                        oracle_check_ok = False
                        void_reasons.append(
                            f"removed-work violation on round {r.get('round')} arm {arm} part C: "
                            f"constructed={c_timed['constructed']}, "
                            f"admitted={c_timed['construct_admitted']}, "
                            f"refused={c_timed['construct_refused']}, "
                            f"walk_ns={c_timed['walk_ns']}"
                        )
                    if c_timed["replayed"] != rec_adm or c_timed["refused_replayed"] != rec_ref:
                        oracle_check_ok = False
                        void_reasons.append(
                            f"C replay coverage violation on round {r.get('round')} arm {arm}: "
                            f"replayed={c_timed['replayed']}/{rec_adm}, "
                            f"refused_replayed={c_timed['refused_replayed']}/{rec_ref}"
                        )
                    if c_timed["replay_lanes"] != rec_lanes or c_timed["replay_fallback"] != rec_fb:
                        oracle_check_ok = False
                        void_reasons.append(
                            f"C replay walk routing mismatch on round {r.get('round')} arm {arm}: "
                            f"replay=({c_timed['replay_lanes']},{c_timed['replay_fallback']}), "
                            f"record=({rec_lanes},{rec_fb})"
                        )
                    if rec_lanes > 0 and c_timed["replay_edge_copy_bytes"] <= 0:
                        oracle_check_ok = False
                        void_reasons.append(
                            f"C replay missing edge-copy bytes on round {r.get('round')} arm {arm}"
                        )
                else:
                    if (
                        c_timed["constructed"] != rec_adm + rec_ref
                        or c_timed["replayed"] != 0
                        or c_timed["refused_replayed"] != 0
                        or c_timed["construct_admitted"] != rec_adm
                        or c_timed["construct_refused"] != rec_ref
                        or c_timed["walk_lanes"] != rec_lanes
                        or c_timed["walk_fallback"] != rec_fb
                        or c_timed["replay_lanes"] != 0
                        or c_timed["replay_fallback"] != 0
                        or c_timed["replay_edge_copy_ns"] != 0
                        or c_timed["replay_edge_copy_bytes"] != 0
                        or c_timed["replay_walk_ns"] != 0
                    ):
                        oracle_check_ok = False
                        void_reasons.append(
                            f"real-C accounting violation on round {r.get('round')} arm {arm}"
                        )

            locks = r.get("lock_acquires_scm")
            frozen = r.get("frozen_lock_free_scm")
            if (
                not isinstance(locks, list)
                or len(locks) != 3
                or not all(type(x) is int for x in locks)
                or not isinstance(frozen, list)
                or len(frozen) != 3
                or not all(type(x) is bool for x in frozen)
            ):
                lock_free_ok = False
                void_reasons.append(
                    f"missing/invalid lock_acquires_scm or frozen_lock_free_scm on round "
                    f"{r.get('round')} arm {arm}"
                )
            else:
                for idx, part in enumerate(("S", "C", "M")):
                    if part in arm and (locks[idx] != 0 or not frozen[idx]):
                        lock_free_ok = False
                        void_reasons.append(
                            f"non-lock-free replay on round {r.get('round')} arm {arm} part {part}: "
                            f"locks={locks[idx]}, frozen={frozen[idx]}"
                        )

            sb = r.get("store_bytes_scmr")
            if isinstance(sb, list) and len(sb) == 4 and all(type(x) is int and x > 0 for x in sb):
                store_bytes_seen.add(tuple(sb))
            else:
                oracle_check_ok = False
                void_reasons.append(
                    f"missing/invalid store_bytes_scmr on round {r.get('round')} arm {arm}"
                )
            sd = r.get("store_distinct_scmr")
            if isinstance(sd, list) and len(sd) == 4 and all(type(x) is int and x > 0 for x in sd):
                store_distinct_seen.add(tuple(sd))
            else:
                oracle_check_ok = False
                void_reasons.append(
                    f"missing/invalid store_distinct_scmr on round {r.get('round')} arm {arm}"
                )
        else:
            locks_sm = r.get("lock_acquires_sm")
            frozen_sm = r.get("frozen_lock_free_sm")
            locks_scm = r.get("lock_acquires_scm")
            frozen_scm = r.get("frozen_lock_free_scm")
            if (
                isinstance(locks_sm, list)
                and len(locks_sm) == 2
                and all(type(x) is int for x in locks_sm)
                and isinstance(frozen_sm, list)
                and len(frozen_sm) == 2
                and all(type(x) is bool for x in frozen_sm)
            ):
                locks_pair, frozen_pair = locks_sm, frozen_sm
            elif (
                isinstance(locks_scm, list)
                and len(locks_scm) == 3
                and all(type(x) is int for x in locks_scm)
                and isinstance(frozen_scm, list)
                and len(frozen_scm) == 3
                and all(type(x) is bool for x in frozen_scm)
            ):
                locks_pair = [locks_scm[0], locks_scm[2]]
                frozen_pair = [frozen_scm[0], frozen_scm[2]]
            else:
                locks_pair, frozen_pair = None, None
            if locks_pair is None or frozen_pair is None:
                lock_free_ok = False
                void_reasons.append(
                    f"missing/invalid lock_acquires_sm or frozen_lock_free_sm on round "
                    f"{r.get('round')} arm {arm}"
                )
            else:
                for idx, part in enumerate(("S", "M")):
                    if part in arm and (locks_pair[idx] != 0 or not frozen_pair[idx]):
                        lock_free_ok = False
                        void_reasons.append(
                            f"non-lock-free replay on round {r.get('round')} arm {arm} part {part}: "
                            f"locks={locks_pair[idx]}, frozen={frozen_pair[idx]}"
                        )
            sb = r.get("store_bytes_smr")
            if isinstance(sb, list) and len(sb) == 3 and all(type(x) is int for x in sb):
                store_bytes_seen.add(tuple(sb))
            else:
                sb4 = r.get("store_bytes_scmr")
                if isinstance(sb4, list) and len(sb4) == 4 and all(type(x) is int for x in sb4):
                    store_bytes_seen.add((sb4[0], sb4[2], sb4[3]))

        if scanner_cpu is not None:
            pin_checked += 1
            if r.get("scanner_pin_ok") is not True:
                pin_broken += 1

    if has_c and len(c_record_seen) > 1:
        oracle_check_ok = False
        void_reasons.append(
            f"c_record Open admission/routing drifted across rows: {sorted(c_record_seen)}"
        )

    if scanner_cpu is not None and pin_checked > 0:
        broken_rate = pin_broken / pin_checked
        if broken_rate > MAX_BROKEN_PIN_RATE:
            void_reasons.append(
                f"scanner pin broken in {pin_broken}/{pin_checked} ({broken_rate:.1%}) > 10%"
            )

    store_bytes_varied = len(store_bytes_seen) > 1 or len(store_distinct_seen) > 1
    if len(store_bytes_seen) > 1:
        store_key = "store_bytes_scmr" if has_c else "store_bytes_smr"
        warnings.append(f"{store_key} varied across rows: {sorted(store_bytes_seen)}")
    if len(store_distinct_seen) > 1:
        warnings.append(f"store_distinct_scmr varied across rows: {sorted(store_distinct_seen)}")

    # 3b. Construction replay edge-copy handover & cold-store walk diagnostics (reported)
    c_diag: dict[str, Any] | None = None
    if has_c:
        by_arm_c: dict[str, list[dict[str, Any]]] = {}
        for r in screen_rows:
            if r.get("termination") == "success" and isinstance(r.get("c_timed"), dict):
                by_arm_c.setdefault(str(r["arm"]), []).append(r["c_timed"])
        workers_k = (
            int(observed_plan["threads"])
            if observed_plan
            and isinstance(observed_plan.get("threads"), int)
            and observed_plan["threads"] > 0
            else None
        )
        c_diag = {}
        if len(c_record_seen) == 1:
            rec_adm, rec_ref, rec_lanes, rec_fb = next(iter(c_record_seen))
            c_diag["record"] = {
                "admitted": rec_adm,
                "refused": rec_ref,
                "walk_lanes": rec_lanes,
                "walk_fallback": rec_fb,
            }
        none_rows_c = by_arm_c.get("none", [])
        c_rows_c = by_arm_c.get("C", [])
        s_rows_c = by_arm_c.get("S", [])
        sc_rows_c = by_arm_c.get("SC", [])
        none_c_ns = (
            statistics.median(x["construct_admitted_ns"] for x in none_rows_c)
            if none_rows_c
            else None
        )
        none_w_ns = statistics.median(x["walk_ns"] for x in none_rows_c) if none_rows_c else None
        if none_c_ns is not None:
            c_diag["none_construct_admitted_ms_sum_median"] = none_c_ns / 1e6
        if none_w_ns is not None:
            c_diag["none_walk_ms_sum_median"] = none_w_ns / 1e6
        if c_rows_c:
            copy_ns = statistics.median(x["replay_edge_copy_ns"] for x in c_rows_c)
            copy_bytes = statistics.median(x["replay_edge_copy_bytes"] for x in c_rows_c)
            rep_w_ns = statistics.median(x["replay_walk_ns"] for x in c_rows_c)
            c_diag["c_replay_edge_copy_ms_sum_median"] = copy_ns / 1e6
            c_diag["c_replay_edge_copy_bytes_median"] = copy_bytes
            c_diag["c_replay_walk_ms_sum_median"] = rep_w_ns / 1e6
            if workers_k:
                c_diag["c_replay_edge_copy_ms_per_worker_median"] = (copy_ns / 1e6) / workers_k
                if none_w_ns is not None:
                    c_diag["delta_walk_c_minus_none_ms_per_worker"] = (
                        (rep_w_ns - none_w_ns) / 1e6 / workers_k
                    )
            if none_c_ns and none_c_ns > 0:
                ratio = copy_ns / none_c_ns
                c_diag["edge_copy_over_construct_ratio"] = ratio
        if s_rows_c and sc_rows_c and workers_k:
            s_w_ns = statistics.median(x["walk_ns"] for x in s_rows_c)
            sc_w_ns = statistics.median(x["replay_walk_ns"] for x in sc_rows_c)
            c_diag["delta_walk_sc_minus_s_ms_per_worker"] = (sc_w_ns - s_w_ns) / 1e6 / workers_k
        if none_c_ns and none_c_ns > 0:
            per_arm_ratio: dict[str, float] = {}
            for arm_name in ("C", "SC", "CM", "CR", "CD"):
                if arm_name in by_arm_c:
                    per_arm_ratio[arm_name] = (
                        statistics.median(x["replay_edge_copy_ns"] for x in by_arm_c[arm_name])
                        / none_c_ns
                    )
            if per_arm_ratio:
                c_diag["per_c_arm_edge_copy_ratio"] = per_arm_ratio
                exceeding = {a: r for a, r in per_arm_ratio.items() if r > EDGE_COPY_WARN_RATIO}
                if exceeding:
                    summary_s = ", ".join(f"{a}={r:.2%}" for a, r in exceeding.items())
                    warnings.append(
                        f"C replay edge-copy handover exceeds {EDGE_COPY_WARN_RATIO:.0%} "
                        f"of real construction CPU ({summary_s}); interpret C room alongside "
                        "handover (registration.md Clarification 6)"
                    )

    # 4. Independent real-default control comparison (none vs real-default)
    has_real_control = bool(plan.get("include_real_control"))
    control_summary: dict[str, Any] = {"present": bool(ctrl_rows)}
    control_ok = has_real_control
    control_drift_warn = False
    if has_real_control:
        by_round_none: dict[int, float] = {}
        for r in screen_rows:
            if r.get("arm") != "none" or r.get("termination") != "success":
                continue
            rnd, wall = r.get("round"), r.get("wall")
            if (
                type(rnd) is int
                and type(wall) in (int, float)
                and math.isfinite(wall)
                and wall > 0
                and rnd not in by_round_none
            ):
                by_round_none[rnd] = float(wall)
        by_round_real: dict[int, float] = {}
        for r in ctrl_rows:
            if r.get("termination") != "success":
                control_ok = False
                continue
            rnd, wall = r.get("round"), r.get("wall")
            if (
                type(rnd) is not int
                or type(wall) not in (int, float)
                or not math.isfinite(wall)
                or wall <= 0
            ):
                control_ok = False
                void_reasons.append(f"invalid timing or round on real-default row: round={rnd!r}")
                continue
            if r.get("copied_bytes") != r.get("out"):
                control_ok = False
                void_reasons.append(
                    f"real-default copied_bytes mismatch on round {rnd}: "
                    f"copied={r.get('copied_bytes')}, out={r.get('out')}"
                )
            if rnd in by_round_real:
                control_ok = False
                void_reasons.append(f"duplicate real-default row in round {rnd}")
                continue
            by_round_real[rnd] = float(wall)
        shared_rounds = sorted(set(by_round_none) & set(by_round_real))
        if len(shared_rounds) < eff_min_rounds:
            control_ok = False
            void_reasons.append(
                f"real-default control incomplete: {len(shared_rounds)} paired rounds < {eff_min_rounds}"
            )
        else:
            diffs = [math.log(by_round_none[k] / by_round_real[k]) for k in shared_rounds]
            mean_d, lo_d, hi_d = mp.interval(diffs)
            ratio_med = statistics.median(
                by_round_none[k] / by_round_real[k] for k in shared_rounds
            )
            control_summary.update(
                {
                    "paired_rounds": len(shared_rounds),
                    "none_over_real_geomean": math.exp(mean_d),
                    "none_over_real_ci95": [math.exp(lo_d), math.exp(hi_d)],
                    "none_over_real_median": ratio_med,
                    "log_diff_mean": mean_d,
                }
            )
            if abs(mean_d) > MAX_CONTROL_DRIFT_LOG:
                control_drift_warn = True
                warnings.append(
                    f"oracle-store control perturbation exceeds 5%: none/real-default="
                    f"{math.exp(mean_d):.4f} [{math.exp(lo_d):.4f}, {math.exp(hi_d):.4f}]"
                )
    elif require_i9:
        void_reasons.append(
            "real-default control is required under --require-i9 (renewal registration §4)"
        )

    # 5. Clock-mode and perf-scope stability check when perf cycles & ref-cycles are recorded
    successful_rows = [r for r in raw_rows if r.get("termination") == "success"]
    expected_arms_for_perf = set(screen_arms) | ({REAL_CONTROL_ARM} if has_real_control else set())
    clock_summary: dict[str, Any] = {
        "present": False,
        "scopes": [],
        "perf_rows": 0,
        "valid_clock_rows": 0,
        "expected_rows": len(successful_rows),
        "multiplexed_rows": 0,
    }
    arm_ratios: dict[str, list[float]] = {}
    perf_scopes: set[str] = set()
    perf_rows = 0
    valid_clock_rows = 0
    mux_rows = 0
    missing_scope_rows = 0
    for r in successful_rows:
        perf = r.get("perf")
        if not isinstance(perf, dict):
            continue
        perf_rows += 1
        scope = perf.get("scope")
        if isinstance(scope, str) and scope:
            perf_scopes.add(scope)
        else:
            missing_scope_rows += 1
        ev = perf.get("events")
        if not isinstance(ev, dict):
            ev = {}
        norm_ev: dict[str, dict[str, Any]] = {}
        row_mux = False
        for ev_name, ev_obj in ev.items():
            if not isinstance(ev_obj, dict):
                continue
            key = _norm_perf_event(str(ev_name))
            if key not in norm_ev or norm_ev[key].get("value") is None:
                norm_ev[key] = ev_obj
            val = ev_obj.get("value")
            pct = ev_obj.get("enabled_pct")
            if isinstance(val, (int, float)) and math.isfinite(val):
                if pct is None or not isinstance(pct, (int, float)) or not math.isfinite(pct):
                    row_mux = True
                elif pct < MIN_PERF_ENABLED_PCT:
                    row_mux = True
        if row_mux:
            mux_rows += 1
        cyc_ev = norm_ev.get("cycles") or {}
        ref_ev = norm_ev.get("ref-cycles") or {}
        cyc = cyc_ev.get("value")
        ref = ref_ev.get("value")
        if (
            isinstance(cyc, (int, float))
            and isinstance(ref, (int, float))
            and math.isfinite(cyc)
            and math.isfinite(ref)
            and cyc > 0
            and ref > 0
        ):
            valid_clock_rows += 1
            arm_ratios.setdefault(str(r.get("arm")), []).append(float(cyc) / float(ref))

    clock_summary["scopes"] = sorted(perf_scopes)
    clock_summary["perf_rows"] = perf_rows
    clock_summary["valid_clock_rows"] = valid_clock_rows
    clock_summary["multiplexed_rows"] = mux_rows
    whole_process_perf_warn = "whole-process" in perf_scopes
    perf_scope_warn = perf_rows > 0 and (missing_scope_rows > 0 or perf_scopes != {"timed-pass"})
    if whole_process_perf_warn:
        warnings.append(
            "perf counters used whole-process scope (Record/Check/sha256sum dilute timed-pass "
            "ratios); prefer --perf-scope timed"
        )
    elif perf_scope_warn:
        warnings.append(
            f"perf counters missing or non-timed scope (scopes={sorted(perf_scopes)}, "
            f"missing={missing_scope_rows}/{perf_rows}); require timed-pass"
        )
    perf_mux_warn = mux_rows > 0
    if perf_mux_warn:
        warnings.append(
            f"perf events multiplexed or missing enabled_pct (<{MIN_PERF_ENABLED_PCT:.1f}% enabled) "
            f"in {mux_rows}/{perf_rows} row(s)"
        )
    perf_incomplete_warn = perf_rows > 0 and (
        valid_clock_rows < len(successful_rows) or not (expected_arms_for_perf <= set(arm_ratios))
    )
    if perf_incomplete_warn:
        warnings.append(
            f"incomplete perf clock telemetry: {valid_clock_rows}/{len(successful_rows)} "
            f"successful rows across {len(arm_ratios)}/{len(expected_arms_for_perf)} expected arms"
        )
    clock_spread_warn = False
    if arm_ratios:
        clock_summary["present"] = True
        arm_meds = {a: statistics.median(vs) for a, vs in arm_ratios.items()}
        lo_c, hi_c = min(arm_meds.values()), max(arm_meds.values())
        spread = (hi_c - lo_c) / lo_c if lo_c > 0 else float("inf")
        clock_summary["per_arm_median_cycles_per_ref"] = arm_meds
        clock_summary["spread_fraction"] = spread
        if spread > MAX_CLOCK_RATIO_SPREAD:
            clock_spread_warn = True
            warnings.append(
                f"clock ratio cycles/ref-cycles spread {spread:.2%} > {MAX_CLOCK_RATIO_SPREAD:.0%} "
                "across arms (check i9 clock modes)"
            )

    # 6. Normalized rows -> frontier/tools/model_pressure.contrasts
    norm_rows = [
        {
            "round": r.get("round"),
            "ideal": _arm_factors(str(r.get("arm")), factors),
            "wall": r.get("wall"),
            "termination": r.get("termination"),
            "out": r.get("out"),
            "hash": r.get("hash"),
        }
        for r in screen_rows
    ]
    report = None
    direct: dict[str, Any] = {}
    complementary: dict[str, Any] = {}
    try:
        report = mp.contrasts(norm_rows, factors, min_rounds=eff_min_rounds)
        d_raw, p_raw = mp.opportunities(report)
        direct = {k: list(v) for k, v in d_raw.items()}
        complementary = {
            f"{a}x{b}": {mk: list(mv) for mk, mv in val.items()} for (a, b), val in p_raw.items()
        }
    except ValueError as exc:
        void_reasons.append(f"model_pressure.contrasts rejected rows: {exc}")

    # 7. Arm median wall & RSS summary
    arm_medians: dict[str, dict[str, Any]] = {}
    for arm in (*screen_arms, REAL_CONTROL_ARM):
        matching = [
            r for r in raw_rows if r.get("arm") == arm and r.get("termination") == "success"
        ]
        if not matching:
            continue
        walls = [float(r["wall"]) for r in matching]
        rss = [int(r["maxrss_kib"]) for r in matching if isinstance(r.get("maxrss_kib"), int)]
        arm_medians[arm] = {
            "n": len(matching),
            "wall_median_s": statistics.median(walls),
            "wall_min_s": min(walls),
            "wall_max_s": max(walls),
            "maxrss_median_kib": statistics.median(rss) if rss else None,
        }

    valid = not void_reasons and report is not None
    oracle_checks = "pass" if (oracle_check_ok and lock_free_ok and valid) else "fail"
    if not has_real_control:
        paired_controls = "absent"
    elif not (control_ok and valid):
        paired_controls = "fail"
    elif control_drift_warn:
        paired_controls = "review-required"
    else:
        paired_controls = "pass"

    if not valid:
        cache_controls = "fail"
    elif (
        store_bytes_varied
        or clock_spread_warn
        or perf_mux_warn
        or perf_scope_warn
        or perf_incomplete_warn
    ):
        cache_controls = "review-required"
    elif clock_summary["present"]:
        cache_controls = "pass"
    else:
        cache_controls = "unmeasured"

    i9_lanes_ok = (not has_c) or (len(c_record_seen) == 1 and next(iter(c_record_seen))[2] > 0)
    i9_rounds_ok = (
        report is not None
        and report["rounds"] >= MIN_ROUNDS_I9
        and has_real_control
        and control_summary.get("paired_rounds", 0) >= MIN_ROUNDS_I9
    )
    receipt_eligible = (
        valid
        and is_i9
        and i9_rounds_ok
        and i9_lanes_ok
        and head_ok
        and fp_ok
        and clean_tree
        and oracle_checks == "pass"
        and paired_controls == "pass"
        and cache_controls == "pass"
    )

    single_store = list(next(iter(store_bytes_seen))) if len(store_bytes_seen) == 1 else None
    result: dict[str, Any] = {
        "verdict": "VALID" if valid else "VOID",
        "receipt_eligible": receipt_eligible,
        "factors": factors,
        "void_reasons": void_reasons,
        "warnings": warnings,
        "label": plan.get("label"),
        "host": plan.get("host"),
        "git": plan.get("git"),
        "plan": observed_plan,
        "oracle_checks": oracle_checks,
        "paired_controls": paired_controls,
        "cache_controls": cache_controls,
        "real_default_control": control_summary,
        "clock_controls": clock_summary,
        "arm_medians": arm_medians,
        "contrasts": {
            "rounds": report["rounds"],
            "singles": {k: list(v) for k, v in report["singles"].items()},
            "pairs": {
                f"{a}x{b}": {mk: list(mv) for mk, mv in val.items()}
                for (a, b), val in report["pairs"].items()
            },
        }
        if report
        else None,
        "opportunities": {"direct": direct, "complementary": complementary},
    }
    if has_c:
        result["store_bytes_scmr"] = single_store
        result["construction_diagnostics"] = c_diag
    else:
        result["store_bytes_smr"] = single_store
    return result


def build_receipt_candidate(
    plan: dict[str, Any],
    res: dict[str, Any],
    *,
    rows_path: str,
    evidence: list[dict[str, str]] | None = None,
) -> dict[str, Any]:
    """Build a schema-1 frontier/model/receipt.json candidate if every gate passes."""
    if not res.get("receipt_eligible"):
        raise ValueError(
            "run is not receipt_eligible "
            f"(verdict={res.get('verdict')}, oracle_checks={res.get('oracle_checks')}, "
            f"paired_controls={res.get('paired_controls')}, cache_controls={res.get('cache_controls')})"
        )
    if (
        not isinstance(rows_path, str)
        or not rows_path.startswith("frontier/model/")
        or ".." in PurePosixPath(rows_path).parts
        or not rows_path.endswith(".jsonl")
    ):
        raise ValueError(
            f"rows_path must be a clean relative path under frontier/model/*.jsonl, got {rows_path!r}"
        )
    git_info = plan["git"]
    baseline = git_info["head"]
    fingerprint = git_info["performance_fingerprint"]
    parts = list(res.get("factors") or plan.get("factors") or FACTORS_5)
    receipt = {
        "schema": 1,
        "state": "validated",
        "baseline": baseline,
        "fingerprint": fingerprint,
        "evidence": evidence or [],
        "cells": [
            {
                "label": res["label"],
                "parts": parts,
                "rows": rows_path,
                "oracle_checks": res["oracle_checks"],
                "paired_controls": res["paired_controls"],
                "cache_controls": res["cache_controls"],
            }
        ],
    }
    state, reason = mp.snapshot(
        receipt, fingerprint, lambda pin: fingerprint if pin == baseline else None
    )
    if state != "current":
        raise ValueError(f"emitted receipt failed model_pressure.snapshot: {state} ({reason})")
    return receipt


def format_report(res: dict[str, Any]) -> str:
    """Format a human-readable diagnostic summary."""
    factors = list(res.get("factors") or FACTORS_5)
    lines = [
        f"Verdict: {res['verdict']} (receipt_eligible={res['receipt_eligible']})",
        f"Cell: {res.get('label')} [{''.join(factors)}]",
        f"Host: {(res.get('host') or {}).get('cpu_model')}",
        f"Observed plan: {res.get('plan')}",
        f"Controls: oracle={res.get('oracle_checks')}, "
        f"paired={res.get('paired_controls')}, cache={res.get('cache_controls')}",
    ]
    if res.get("store_bytes_scmr"):
        s_b, c_b, m_b, r_b = res["store_bytes_scmr"]
        lines.append(
            f"Oracle stores: S={s_b / 1048576:.2f} MiB, C={c_b / 1048576:.2f} MiB, "
            f"M={m_b / 1048576:.2f} MiB, R={r_b / 1048576:.2f} MiB "
            f"(total={(s_b + c_b + m_b + r_b) / 1048576:.2f} MiB)"
        )
    elif res.get("store_bytes_smr"):
        s_b, m_b, r_b = res["store_bytes_smr"]
        lines.append(
            f"Oracle stores: S={s_b / 1048576:.2f} MiB, M={m_b / 1048576:.2f} MiB, "
            f"R={r_b / 1048576:.2f} MiB (total={(s_b + m_b + r_b) / 1048576:.2f} MiB)"
        )
    c_diag = res.get("construction_diagnostics")
    if isinstance(c_diag, dict) and c_diag:
        rec = c_diag.get("record") or {}
        if rec:
            lines.append(
                f"C coverage: admitted={rec['admitted']}, refused={rec['refused']}, "
                f"walk_lanes={rec['walk_lanes']}, walk_fallback={rec['walk_fallback']}"
            )
        if c_diag.get("c_replay_edge_copy_ms_per_worker_median") is not None:
            ratio_s = (
                f" ({c_diag['edge_copy_over_construct_ratio']:.2%} of real C)"
                if c_diag.get("edge_copy_over_construct_ratio") is not None
                else ""
            )
            lines.append(
                f"C handover: edge_copy={c_diag['c_replay_edge_copy_ms_per_worker_median']:.2f} "
                f"ms/w ({c_diag['c_replay_edge_copy_ms_sum_median']:.2f} ms sum, "
                f"{c_diag['c_replay_edge_copy_bytes_median'] / 1048576:.2f} MiB){ratio_s}"
            )
        if c_diag.get("delta_walk_c_minus_none_ms_per_worker") is not None:
            sc_s = (
                f", Δwalk(SC-S)={c_diag['delta_walk_sc_minus_s_ms_per_worker']:+.2f} ms/w"
                if c_diag.get("delta_walk_sc_minus_s_ms_per_worker") is not None
                else ""
            )
            lines.append(
                f"C cold-store walk shift: Δwalk(C-none)="
                f"{c_diag['delta_walk_c_minus_none_ms_per_worker']:+.2f} ms/w{sc_s}"
            )
    ctrl = res.get("real_default_control") or {}
    if ctrl.get("none_over_real_geomean") is not None:
        lo, hi = ctrl["none_over_real_ci95"]
        lines.append(
            f"Independent control (none / real-default, n={ctrl['paired_rounds']}): "
            f"{ctrl['none_over_real_geomean']:.4f}x [{lo:.4f}, {hi:.4f}]"
        )
    for w in res["warnings"]:
        lines.append(f"WARNING: {w}")
    for v in res["void_reasons"]:
        lines.append(f"VOID REASON: {v}")
    c = res.get("contrasts")
    if c:
        lines.append(f"\nDirect singles (log wall saving y0 - yP, n={c['rounds']} rounds):")
        for part in factors:
            m, lo, hi = c["singles"][part]
            ratio = math.exp(-m)
            lines.append(f"  {part}: log={m:+.4f} [{lo:+.4f}, {hi:+.4f}] (wall ratio {ratio:.4f}x)")
        lines.append("\nPairwise contrasts (joint, 4q=I(P,Q), P|Q, Q|P):")
        for key, vals in sorted(c["pairs"].items()):
            j = vals["joint"]
            inter = vals["interaction"]
            pq = vals["p_given_q"]
            qp = vals["q_given_p"]
            lines.append(
                f"  {key}: joint={j[0]:+.4f} [{j[1]:+.4f}, {j[2]:+.4f}] | "
                f"4q={inter[0]:+.4f} [{inter[1]:+.4f}, {inter[2]:+.4f}] | "
                f"P|Q={pq[0]:+.4f} [{pq[1]:+.4f}, {pq[2]:+.4f}] | "
                f"Q|P={qp[0]:+.4f} [{qp[1]:+.4f}, {qp[2]:+.4f}]"
            )
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint for scoring a completed run directory."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--dir", type=Path, required=True, dest="run_dir")
    ap.add_argument("--require-i9", action="store_true")
    ap.add_argument("--json", action="store_true", dest="as_json")
    ap.add_argument("--out", type=Path, default=None)
    ap.add_argument("--emit-receipt", type=Path, default=None)
    ap.add_argument("--rows-path", default=None)
    ap.add_argument("--evidence-commit", default=None)
    ap.add_argument("--evidence-path", default=None)
    args = ap.parse_args(argv)

    plan = json.loads((args.run_dir / "plan.json").read_text(encoding="utf-8"))
    raw_rows = [
        json.loads(line)
        for line in (args.run_dir / "raw_runs.jsonl").read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    res = evaluate_run(plan, raw_rows, require_i9=args.require_i9)
    if args.out:
        args.out.write_text(json.dumps(res, indent=2) + "\n", encoding="utf-8")
    if args.emit_receipt:
        if not args.rows_path:
            print(
                "error: --emit-receipt requires --rows-path under frontier/model/", file=sys.stderr
            )
            return 1
        ev: list[dict[str, str]] = []
        if args.evidence_commit and args.evidence_path:
            ev.append({"commit": args.evidence_commit, "path": args.evidence_path})
        try:
            receipt = build_receipt_candidate(plan, res, rows_path=args.rows_path, evidence=ev)
        except ValueError as exc:
            print(f"error: {exc}", file=sys.stderr)
            return 1
        args.emit_receipt.parent.mkdir(parents=True, exist_ok=True)
        args.emit_receipt.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    if args.as_json:
        print(json.dumps(res, indent=2))
    else:
        print(format_report(res))
    return 0 if res["verdict"] == "VALID" else 1


if __name__ == "__main__":
    raise SystemExit(main())
