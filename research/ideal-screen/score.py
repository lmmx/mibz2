#!/usr/bin/env python3
"""Score and validate a paired four-factor (S/M/R/D) ideal-parts screen run.

Enforces the frozen VOID and control checks from renewal-s4-registration.md, computes paired
contrasts directly via frontier/tools/model_pressure.contrasts, and optionally emits a
receipt candidate only when every hardware and control gate passes.

Usage:
    python3 research/ideal-screen/score.py --dir RUN_DIR [--require-i9] [--json]
"""

from __future__ import annotations

import argparse
import json
import math
import statistics
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
TOOLS_DIR = ROOT / "frontier" / "tools"
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import model_pressure as mp  # type: ignore[import-not-found]

FACTORS = ["S", "M", "R", "D"]
ARMS = ("none", "S", "M", "R", "D", "SM", "SR", "SD", "MR", "MD", "RD")
REAL_CONTROL_ARM = "real-default"
PLAN_KEYS = ("threads", "window", "lazy", "service", "pipelined")

MAX_BROKEN_PIN_RATE = 0.10
MAX_CONTROL_DRIFT_LOG = math.log(1.05)  # 5% symmetric bound on none / real-default
MAX_CLOCK_RATIO_SPREAD = 0.05  # 5% cycles/ref-cycles spread across arms


def _arm_factors(arm: str) -> list[str]:
    return [] if arm == "none" else [f for f in FACTORS if f in arm]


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

    expected_rounds = int(plan.get("rounds", 8))
    eff_min_rounds = max(8, expected_rounds if min_rounds is None else min_rounds)
    expected_hash = plan.get("expected_output_sha256")
    settle_s = float(plan.get("settle_s", 0.0))
    if 0.0 < settle_s < 1.0:
        void_reasons.append(f"invalid settle_s={settle_s} inside HWP hysteresis window (0, 1.0)")

    cpu_model = str((plan.get("host") or {}).get("cpu_model") or "")
    is_i9 = "i9-10900K" in cpu_model
    if require_i9 and not is_i9:
        void_reasons.append(f"hardware mismatch: expected i9-10900K, got {cpu_model!r}")

    screen_rows = [r for r in raw_rows if r.get("arm") in ARMS]
    ctrl_rows = [r for r in raw_rows if r.get("arm") == REAL_CONTROL_ARM]
    unknown_arms = sorted(
        {str(r.get("arm")) for r in raw_rows if r.get("arm") not in (*ARMS, REAL_CONTROL_ARM)}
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
        if expected_hash and observed_hash != expected_hash:
            void_reasons.append(
                f"output SHA-256 {observed_hash} differs from frozen expected {expected_hash}"
            )
        if not isinstance(observed_out, int) or observed_out <= 0:
            void_reasons.append(f"invalid output byte count: {observed_out!r}")

    # 2. Plan invariance across all screen and real-default arms
    plans = {
        tuple(r.get(k) for k in PLAN_KEYS)
        for r in raw_rows
        if r.get("termination") == "success"
    }
    observed_plan = None
    if len(plans) == 1:
        observed_plan = dict(zip(PLAN_KEYS, next(iter(plans)), strict=True))
    elif len(plans) > 1:
        void_reasons.append(f"decoder plan drifted across arms/rounds: {sorted(plans)}")

    # 3. Removed-work & lock-free replay checks on screen arms
    oracle_check_ok = True
    lock_free_ok = True
    pin_checked = 0
    pin_broken = 0
    scanner_cpu = (plan.get("placement") or {}).get("scanner_cpu")
    store_bytes_seen: set[tuple[int, ...]] = set()

    for r in screen_rows:
        if r.get("termination") != "success":
            oracle_check_ok = False
            continue
        arm = str(r["arm"])
        blocks = r.get("blocks")
        out_bytes = r.get("out")
        smr = r.get("real_replay_smr")
        if (
            not isinstance(blocks, int)
            or blocks <= 0
            or not isinstance(smr, list)
            or len(smr) != 3
        ):
            oracle_check_ok = False
            void_reasons.append(f"missing/invalid blocks or real_replay_smr on round {r.get('round')} arm {arm}")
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
        locks = r.get("lock_acquires_sm")
        frozen = r.get("frozen_lock_free_sm")
        if locks is not None and frozen is not None:
            for idx, part in enumerate(("S", "M")):
                if part in arm:
                    if locks[idx] != 0 or not frozen[idx]:
                        lock_free_ok = False
                        void_reasons.append(
                            f"non-lock-free replay on round {r.get('round')} arm {arm} part {part}: "
                            f"locks={locks[idx]}, frozen={frozen[idx]}"
                        )
        sb = r.get("store_bytes_smr")
        if isinstance(sb, list) and len(sb) == 3 and all(isinstance(x, int) for x in sb):
            store_bytes_seen.add(tuple(sb))
        if scanner_cpu is not None:
            pin_checked += 1
            if r.get("scanner_pin_ok") is not True:
                pin_broken += 1

    if scanner_cpu is not None and pin_checked > 0:
        broken_rate = pin_broken / pin_checked
        if broken_rate > MAX_BROKEN_PIN_RATE:
            void_reasons.append(
                f"scanner pin broken in {pin_broken}/{pin_checked} ({broken_rate:.1%}) > 10%"
            )

    if len(store_bytes_seen) > 1:
        warnings.append(f"store_bytes_smr varied across rows: {sorted(store_bytes_seen)}")

    # 4. Independent real-default control comparison (none vs real-default)
    control_summary: dict[str, Any] = {"present": bool(ctrl_rows)}
    control_ok = True
    if plan.get("include_real_control"):
        by_round_none = {
            r["round"]: r["wall"]
            for r in screen_rows
            if r.get("arm") == "none" and r.get("termination") == "success"
        }
        by_round_real = {
            r["round"]: r["wall"]
            for r in ctrl_rows
            if r.get("termination") == "success"
        }
        shared_rounds = sorted(set(by_round_none) & set(by_round_real))
        if len(shared_rounds) < eff_min_rounds:
            control_ok = False
            void_reasons.append(
                f"real-default control incomplete: {len(shared_rounds)} paired rounds < {eff_min_rounds}"
            )
        else:
            diffs = [math.log(by_round_none[k] / by_round_real[k]) for k in shared_rounds]
            mean_d, lo_d, hi_d = mp.interval(diffs)
            ratio_med = statistics.median(by_round_none[k] / by_round_real[k] for k in shared_rounds)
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
                warnings.append(
                    f"oracle-store control perturbation exceeds 5%: none/real-default="
                    f"{math.exp(mean_d):.4f} [{math.exp(lo_d):.4f}, {math.exp(hi_d):.4f}]"
                )

    # 5. Clock-mode stability check when perf cycles & ref-cycles are recorded
    clock_summary: dict[str, Any] = {"present": False}
    arm_ratios: dict[str, list[float]] = {}
    for r in raw_rows:
        perf = r.get("perf") or {}
        ev = perf.get("events") or {}
        cyc = (ev.get("cycles") or {}).get("value")
        ref = (ev.get("ref-cycles") or {}).get("value")
        if cyc and ref and ref > 0:
            arm_ratios.setdefault(str(r.get("arm")), []).append(cyc / ref)
    if arm_ratios:
        clock_summary["present"] = True
        arm_meds = {a: statistics.median(vs) for a, vs in arm_ratios.items()}
        lo_c, hi_c = min(arm_meds.values()), max(arm_meds.values())
        spread = (hi_c - lo_c) / lo_c if lo_c > 0 else float("inf")
        clock_summary["per_arm_median_cycles_per_ref"] = arm_meds
        clock_summary["spread_fraction"] = spread
        if spread > MAX_CLOCK_RATIO_SPREAD:
            warnings.append(
                f"clock ratio cycles/ref-cycles spread {spread:.2%} > {MAX_CLOCK_RATIO_SPREAD:.0%} "
                "across arms (check i9 clock modes)"
            )

    # 6. Normalized rows -> frontier/tools/model_pressure.contrasts
    norm_rows = [
        {
            "round": r.get("round"),
            "ideal": _arm_factors(str(r.get("arm"))),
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
        report = mp.contrasts(norm_rows, FACTORS, min_rounds=eff_min_rounds)
        d_raw, p_raw = mp.opportunities(report)
        direct = {k: list(v) for k, v in d_raw.items()}
        complementary = {
            f"{a}x{b}": {mk: list(mv) for mk, mv in val.items()}
            for (a, b), val in p_raw.items()
        }
    except ValueError as exc:
        void_reasons.append(f"model_pressure.contrasts rejected rows: {exc}")

    # 7. Arm median wall & RSS summary
    arm_medians: dict[str, dict[str, Any]] = {}
    for arm in (*ARMS, REAL_CONTROL_ARM):
        matching = [r for r in raw_rows if r.get("arm") == arm and r.get("termination") == "success"]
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
    receipt_eligible = valid and is_i9 and bool(plan.get("git", {}).get("head")) and bool(
        plan.get("git", {}).get("performance_fingerprint")
    ) and not plan.get("git", {}).get("dirty")

    return {
        "verdict": "VALID" if valid else "VOID",
        "receipt_eligible": receipt_eligible,
        "void_reasons": void_reasons,
        "warnings": warnings,
        "label": plan.get("label"),
        "host": plan.get("host"),
        "git": plan.get("git"),
        "plan": observed_plan,
        "oracle_checks": "pass" if (oracle_check_ok and lock_free_ok and valid) else "fail",
        "paired_controls": "pass" if (control_ok and valid) else "fail",
        "store_bytes_smr": list(next(iter(store_bytes_seen))) if len(store_bytes_seen) == 1 else None,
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


def format_report(res: dict[str, Any]) -> str:
    """Format a human-readable diagnostic summary."""
    lines = [
        f"Verdict: {res['verdict']} (receipt_eligible={res['receipt_eligible']})",
        f"Cell: {res.get('label')}",
        f"Host: {(res.get('host') or {}).get('cpu_model')}",
        f"Observed plan: {res.get('plan')}",
    ]
    if res["store_bytes_smr"]:
        s_b, m_b, r_b = res["store_bytes_smr"]
        lines.append(
            f"Oracle stores: S={s_b / 1048576:.2f} MiB, M={m_b / 1048576:.2f} MiB, "
            f"R={r_b / 1048576:.2f} MiB (total={(s_b + m_b + r_b) / 1048576:.2f} MiB)"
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
        for part in FACTORS:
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
    if args.as_json:
        print(json.dumps(res, indent=2))
    else:
        print(format_report(res))
    return 0 if res["verdict"] == "VALID" else 1


if __name__ == "__main__":
    raise SystemExit(main())
