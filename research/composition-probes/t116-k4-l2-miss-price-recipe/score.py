"""Deterministic reducer for the K=4 shipped Open walk L2-miss price a on the i9-10900K.

Computes a = (stalls_l2 / l2_miss) * instructions / (cycles - stalls_l2) with separate
accounting for inclusive walk attribution, flat leaf diagnostic, unresolved ancestry,
whole-process perf stat totals, and L3-hit vs DRAM breakdown.
"""

import csv
import json
from pathlib import Path
from statistics import median
import sys

from build import SCREEN, sha
from capture import CORE_EVENTS, DIAG_RECORD_EVENTS

PASSES = SCREEN["passes"]
ROUNDS = SCREEN["rounds"]
CALLGRIND_IR_PER_PASS = SCREEN["callgrind_k4_walk_ir_per_pass"]
CALLGRIND_DLMR_PER_PASS = SCREEN["callgrind_k4_walk_dlmr_per_pass"]

MIN_ROUND_WALK_SAMPLES = 5_000
MIN_POOLED_WALK_SAMPLES = 100_000
MAX_UNRESOLVED_FRACTION = 0.005
WALL_OVERHEAD_BAND = (0.95, 1.05)
STAT_RECORD_CONSISTENCY_BAND = (0.95, 1.05)
K4_F0_HARD_BAND = (0.85, 1.15)
K4_F0_TIGHT_BAND = (0.95, 1.05)

# Frozen T120 / T124 decision thresholds (Ir-equivalents per avoided L2 miss).
T120_CLOSE_UPPER = 95.0
T120_PORT_IP_LOWER = 105.0
T120_PORT_BOTH_LOWER = 130.0
T124_VIABLE_LOWER = 242.0


def write_json(path, obj):
    Path(path).write_text(json.dumps(obj, indent=2, sort_keys=True, allow_nan=False) + "\n")


def exact_sign_interval(values):
    """Exact two-sided sign interval for n=12 ([sorted[2], sorted[9]], 96.14% coverage)."""
    ordered = sorted(values)
    if len(ordered) != ROUNDS:
        raise ValueError(f"expected {ROUNDS} values for exact sign interval, got {len(ordered)}")
    return {"median": median(ordered), "interval": [ordered[2], ordered[9]]}


def has_half_separation(values):
    """True when all first-half values lie strictly below or above all second-half values (2/924)."""
    half = len(values) // 2
    first, second = values[:half], values[half:]
    return max(first) < min(second) or max(second) < min(first)


def compute_price(counts):
    """Compute a = (stalls_l2 / l2_miss) * instructions / (cycles - stalls_l2)."""
    cycles = counts["cycles"]
    instructions = counts["instructions"]
    stalls_l2 = counts["stalls_l2"]
    l2_miss = counts["l2_miss"]
    if instructions <= 0 or l2_miss <= 0 or stalls_l2 <= 0 or cycles <= stalls_l2:
        raise ValueError(
            f"invalid price inputs: cycles={cycles}, instructions={instructions}, "
            f"stalls_l2={stalls_l2}, l2_miss={l2_miss}"
        )
    stalls_per_miss = stalls_l2 / l2_miss
    nonstall_ipc = instructions / (cycles - stalls_l2)
    return {
        "a": stalls_per_miss * nonstall_ipc,
        "stalls_l2_per_l2_miss": stalls_per_miss,
        "nonstall_ipc": nonstall_ipc,
        "ipc": instructions / cycles,
        "l2_stall_share": stalls_l2 / cycles,
        "cycles_per_pass": cycles / PASSES,
        "instructions_per_pass": instructions / PASSES,
        "stalls_l2_per_pass": stalls_l2 / PASSES,
        "l2_miss_per_pass": l2_miss / PASSES,
        "ir_vs_callgrind": (instructions / PASSES) / CALLGRIND_IR_PER_PASS,
        "l2_miss_vs_callgrind": (l2_miss / PASSES) / CALLGRIND_DLMR_PER_PASS,
    }


def scope_counts(row, scope):
    if scope == "total":
        return dict(row["groups"].get("primary", {}).get("counts", {}))
    field = {"inclusive": "walk", "flat": "flat"}[scope]
    return {
        key: sample["period_sums"].get(field, 0)
        for key, sample in row["sampled"].items()
    }


def collect_rounds(out):
    path = Path(out) / "rounds.json"
    records = json.loads(path.read_text())
    if len(records) != ROUNDS:
        raise ValueError(f"incomplete round grid: {len(records)} != {ROUNDS}")
    for idx, row in enumerate(records):
        if row["round"] != idx:
            raise ValueError(f"out-of-order or duplicate round {row['round']} at index {idx}")
        if row.get("wall", 0) <= 0:
            raise ValueError(f"invalid unprofiled wall at round {idx}")
    return records, sha(path)


def qualify_core(records):
    """Qualify inclusive walk attribution, sample support, overhead, stat parity, and K4-F0."""
    issues = {}
    pooled_samples = {k: 0 for k in CORE_EVENTS}
    pooled_walk = {k: 0 for k in CORE_EVENTS}
    pooled_unresolved = {k: 0 for k in CORE_EVENTS}
    pooled_flat = {k: 0 for k in CORE_EVENTS}
    overhead_ratios = {k: [] for k in CORE_EVENTS}
    stat_consistency = {k: [] for k in CORE_EVENTS}
    max_unresolved_ratio = {k: 0.0 for k in CORE_EVENTS}
    min_round_samples = {k: None for k in CORE_EVENTS}

    for row in records:
        wall = row["wall"]
        stat_primary = row["groups"].get("primary", {}).get("counts", {})
        for key in CORE_EVENTS:
            sample = row["sampled"].get(key)
            if sample is None:
                issues[key] = "missing recording in one or more rounds"
                continue
            s_walk = sample["samples"].get("walk", 0)
            w = sample["period_sums"].get("walk", 0)
            u = sample["period_sums"].get("unresolved", 0)
            f_sum = sample["period_sums"].get("flat", 0)
            all_sum = sample["period_sums"].get("all", 0)
            pooled_samples[key] += s_walk
            pooled_walk[key] += w
            pooled_unresolved[key] += u
            pooled_flat[key] += f_sum
            min_round_samples[key] = (
                s_walk if min_round_samples[key] is None else min(min_round_samples[key], s_walk)
            )
            if s_walk < MIN_ROUND_WALK_SAMPLES:
                issues.setdefault(
                    key, f"round walk samples below {MIN_ROUND_WALK_SAMPLES} (min {s_walk})"
                )
            if w <= 0:
                issues.setdefault(key, "zero walk period sum")
            else:
                u_frac = u / w
                max_unresolved_ratio[key] = max(max_unresolved_ratio[key], u_frac)
                if u_frac > MAX_UNRESOLVED_FRACTION:
                    issues.setdefault(
                        key, f"unresolved/walk exceeded {MAX_UNRESOLVED_FRACTION:.3f} (max {u_frac:.4f})"
                    )
            overhead_ratios[key].append(sample["profiled_wall"] / wall)
            if stat_primary.get(key, 0) > 0:
                stat_consistency[key].append(all_sum / stat_primary[key])

    median_overhead = {}
    median_stat_consistency = {}
    for key in CORE_EVENTS:
        if pooled_samples[key] < MIN_POOLED_WALK_SAMPLES:
            issues.setdefault(
                key,
                f"pooled walk samples {pooled_samples[key]} below {MIN_POOLED_WALK_SAMPLES}",
            )
        if len(overhead_ratios[key]) == ROUNDS:
            med_oh = median(overhead_ratios[key])
            median_overhead[key] = med_oh
            if not (WALL_OVERHEAD_BAND[0] <= med_oh <= WALL_OVERHEAD_BAND[1]):
                issues.setdefault(
                    key, f"median profiled/unprofiled wall {med_oh:.4f} outside [0.95, 1.05]"
                )
        if len(stat_consistency[key]) == ROUNDS:
            med_sc = median(stat_consistency[key])
            median_stat_consistency[key] = med_sc
            if not (
                STAT_RECORD_CONSISTENCY_BAND[0] <= med_sc <= STAT_RECORD_CONSISTENCY_BAND[1]
            ):
                issues.setdefault(
                    key,
                    f"median perf-record/perf-stat process ratio {med_sc:.4f} outside [0.95, 1.05]",
                )
        elif key not in issues:
            issues[key] = "missing primary perf stat group for whole-process consistency check"

    # Single-arm K4-F0 check against pinned Callgrind walk Ir = 843,205,123 per pass.
    denom = ROUNDS * PASSES * CALLGRIND_IR_PER_PASS
    k4_f0 = {"target_ir_per_pass": CALLGRIND_IR_PER_PASS}
    if pooled_walk["instructions"] > 0 and "instructions" not in issues:
        lo_ratio = pooled_walk["instructions"] / denom
        hi_ratio = (pooled_walk["instructions"] + pooled_unresolved["instructions"]) / denom
        flat_ratio = pooled_flat["instructions"] / denom
        hard_ok = K4_F0_HARD_BAND[0] <= lo_ratio and hi_ratio <= K4_F0_HARD_BAND[1]
        tight_ok = K4_F0_TIGHT_BAND[0] <= lo_ratio and hi_ratio <= K4_F0_TIGHT_BAND[1]
        k4_f0.update(
            {
                "inclusive_ir_per_pass_interval": [
                    pooled_walk["instructions"] / (ROUNDS * PASSES),
                    (pooled_walk["instructions"] + pooled_unresolved["instructions"])
                    / (ROUNDS * PASSES),
                ],
                "inclusive_ratio_interval": [lo_ratio, hi_ratio],
                "flat_ratio": flat_ratio,
                "status": "pass" if hard_ok else "fail",
                "within_5pct": tight_ok,
            }
        )
        if not hard_ok:
            issues["instructions"] = (
                f"K4-F0 mismatch: inclusive Ir/Callgrind [{lo_ratio:.4f}, {hi_ratio:.4f}] outside [0.85, 1.15]"
            )
    else:
        k4_f0["status"] = "unavailable"

    return {
        "qualified": not issues,
        "issues": issues,
        "k4_f0": k4_f0,
        "pooled_walk_samples": pooled_samples,
        "min_round_walk_samples": min_round_samples,
        "pooled_walk_weights": pooled_walk,
        "pooled_unresolved_weights": pooled_unresolved,
        "max_unresolved_over_walk": max_unresolved_ratio,
        "median_profiled_wall_ratio": median_overhead,
        "median_record_over_stat_all": median_stat_consistency,
    }


def attribution_sensitivity_bounds(pooled_walk, pooled_unresolved):
    """Exact worst-case [W, W+U] interval for a by monotonicity in (I, S) vs (C, M)."""
    wi, ui = pooled_walk["instructions"], pooled_unresolved["instructions"]
    wc, uc = pooled_walk["cycles"], pooled_unresolved["cycles"]
    ws, us = pooled_walk["stalls_l2"], pooled_unresolved["stalls_l2"]
    wm, um = pooled_walk["l2_miss"], pooled_unresolved["l2_miss"]
    if wi <= 0 or wm <= 0 or ws <= 0 or wc <= ws + us:
        return {"unavailable": "inputs not strictly positive over [W, W+U]"}
    a_lo = (ws / (wm + um)) * (wi / ((wc + uc) - ws))
    a_hi = ((ws + us) / wm) * ((wi + ui) / (wc - (ws + us)))
    return {"interval": [a_lo, a_hi]}


def summarize_scope(records, scope):
    per_round = []
    for row in records:
        counts = scope_counts(row, scope)
        if not all(k in counts for k in CORE_EVENTS):
            return {"unavailable": f"incomplete {scope} core events"}
        try:
            per_round.append(compute_price(counts))
        except ValueError as exc:
            return {"unavailable": f"invalid {scope} price inputs: {exc}"}
    metrics = {}
    for field in (
        "a",
        "stalls_l2_per_l2_miss",
        "nonstall_ipc",
        "ipc",
        "l2_stall_share",
        "cycles_per_pass",
        "instructions_per_pass",
        "stalls_l2_per_pass",
        "l2_miss_per_pass",
        "ir_vs_callgrind",
        "l2_miss_vs_callgrind",
    ):
        metrics[field] = exact_sign_interval([item[field] for item in per_round])
    metrics["drift_half_separation_a"] = has_half_separation([item["a"] for item in per_round])
    return metrics


def summarize_l3_diagnostics(records):
    diag = {}
    # Whole-process perf stat L3 breakdown (Group B vs Group A).
    stat_ratios = {"stalls_l3_over_stalls_l2": [], "l3_miss_over_l2_miss": [], "l3_hit_over_l2_miss": []}
    for row in records:
        p = row["groups"].get("primary", {}).get("counts", {})
        g3 = row["groups"].get("l3_diag", {}).get("counts", {})
        if p.get("stalls_l2", 0) > 0 and "stalls_l3" in g3:
            stat_ratios["stalls_l3_over_stalls_l2"].append(g3["stalls_l3"] / p["stalls_l2"])
        if p.get("l2_miss", 0) > 0 and "l3_miss" in g3 and "l3_hit" in g3:
            stat_ratios["l3_miss_over_l2_miss"].append(g3["l3_miss"] / p["l2_miss"])
            stat_ratios["l3_hit_over_l2_miss"].append(g3["l3_hit"] / p["l2_miss"])
    diag["total_stat"] = {
        k: exact_sign_interval(v) if len(v) == ROUNDS else {"unavailable": f"{len(v)}/{ROUNDS} rounds"}
        for k, v in stat_ratios.items()
    }

    # Optional sampled inclusive L3 breakdown (never gates primary a).
    sampled_diag = {}
    for key, denom_key in (("stalls_l3", "stalls_l2"), ("l3_miss", "l2_miss")):
        ratios = []
        pooled_s = 0
        max_u = 0.0
        for row in records:
            s = row["sampled"].get(key)
            d = row["sampled"].get(denom_key)
            if s is None or d is None or d["period_sums"].get("walk", 0) <= 0:
                continue
            w = s["period_sums"].get("walk", 0)
            u = s["period_sums"].get("unresolved", 0)
            pooled_s += s["samples"].get("walk", 0)
            if w > 0:
                max_u = max(max_u, u / w)
            ratios.append(w / d["period_sums"]["walk"])
        if len(ratios) == ROUNDS:
            sampled_diag[f"{key}_over_{denom_key}"] = {
                **exact_sign_interval(ratios),
                "pooled_walk_samples": pooled_s,
                "max_unresolved_over_walk": max_u,
            }
        else:
            sampled_diag[f"{key}_over_{denom_key}"] = {"unavailable": f"{len(ratios)}/{ROUNDS} rounds"}
    diag["inclusive_sampled"] = sampled_diag
    return diag


def classify_decisions(inclusive_summary, qual):
    """Apply frozen T120/T124 bands to the qualified inclusive sign interval [a_lo, a_hi]."""
    if not qual["qualified"] or "a" not in inclusive_summary:
        return {
            "t120": "WITHHELD",
            "t124": "WITHHELD",
            "reason": "core PMU qualification failed",
        }
    if inclusive_summary["drift_half_separation_a"]:
        return {
            "t120": "WITHHELD",
            "t124": "WITHHELD",
            "reason": "first-half vs second-half complete separation on per-round a",
        }
    a_lo, a_hi = inclusive_summary["a"]["interval"]
    if a_lo >= T120_PORT_BOTH_LOWER:
        t120 = "PORT-T120-BOTH"
    elif a_lo >= T120_PORT_IP_LOWER:
        t120 = "PORT-T120-IP"
    elif a_hi <= T120_CLOSE_UPPER:
        t120 = "CLOSE-T120"
    else:
        t120 = "BORDERLINE-T120"

    if a_lo >= T124_VIABLE_LOWER:
        t124 = "T124-VIABLE"
    elif a_hi < T124_VIABLE_LOWER:
        t124 = "CLOSE-T124"
    else:
        t124 = "BORDERLINE-T124"

    return {
        "t120": t120,
        "t124": t124,
        "scope_note": "single-core pinned CPU 2; multi-worker L3/DRAM contention is outside this measurement",
    }


def write_rounds_csv(out, records):
    fields = [
        "round",
        "wall_ms",
        "process_wall_ms",
        "stat_cycles",
        "stat_instructions",
        "stat_stalls_l2",
        "stat_l2_miss",
        "inc_cycles",
        "inc_instructions",
        "inc_stalls_l2",
        "inc_l2_miss",
        "inc_a",
        "flat_a",
        "total_a",
    ]
    path = Path(out) / "rounds.csv"
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=fields)
        writer.writeheader()
        for row in records:
            stat_p = row["groups"].get("primary", {}).get("counts", {})
            inc = scope_counts(row, "inclusive")
            flt = scope_counts(row, "flat")
            rec = {
                "round": row["round"],
                "wall_ms": row["wall"],
                "process_wall_ms": row.get("process_wall", ""),
                "stat_cycles": stat_p.get("cycles", ""),
                "stat_instructions": stat_p.get("instructions", ""),
                "stat_stalls_l2": stat_p.get("stalls_l2", ""),
                "stat_l2_miss": stat_p.get("l2_miss", ""),
                "inc_cycles": inc.get("cycles", ""),
                "inc_instructions": inc.get("instructions", ""),
                "inc_stalls_l2": inc.get("stalls_l2", ""),
                "inc_l2_miss": inc.get("l2_miss", ""),
                "inc_a": "",
                "flat_a": "",
                "total_a": "",
            }
            for col, src in (("inc_a", inc), ("flat_a", flt), ("total_a", stat_p)):
                if all(k in src for k in CORE_EVENTS):
                    try:
                        rec[col] = f"{compute_price(src)['a']:.6f}"
                    except ValueError:
                        pass
            writer.writerow(rec)
    return path


def reduce_runs(out):
    out = Path(out)
    records, rounds_sha = collect_rounds(out)
    walls = [r["wall"] for r in records]
    proc_walls = [r["process_wall"] for r in records]
    wall_summary = {
        "wall_ms": exact_sign_interval(walls),
        "wall_ms_per_pass": exact_sign_interval([w / PASSES for w in walls]),
        "process_wall_ms": exact_sign_interval(proc_walls),
        "drift_half_separation_wall": has_half_separation(walls),
    }

    qual = qualify_core(records)
    inclusive = summarize_scope(records, "inclusive")
    flat = summarize_scope(records, "flat")
    total = summarize_scope(records, "total")
    l3_diag = summarize_l3_diagnostics(records)

    all_core_rounds_present = all(
        k in row["sampled"] for row in records for k in CORE_EVENTS
    )
    if not all_core_rounds_present:
        pooled_inclusive = {"unavailable": "incomplete inclusive core events"}
        attr_bounds = {"unavailable": "incomplete inclusive core events"}
    elif not all(qual["pooled_walk_weights"][k] > 0 for k in CORE_EVENTS):
        pooled_inclusive = {"unavailable": "core PMU qualification incomplete"}
        attr_bounds = {"unavailable": "core PMU qualification incomplete"}
    else:
        try:
            pooled_counts = {
                k: qual["pooled_walk_weights"][k] / ROUNDS for k in CORE_EVENTS
            }
            pooled_inclusive = compute_price(pooled_counts)
            attr_bounds = attribution_sensitivity_bounds(
                qual["pooled_walk_weights"], qual["pooled_unresolved_weights"]
            )
        except ValueError as exc:
            pooled_inclusive = {"unavailable": str(exc)}
            attr_bounds = {"unavailable": str(exc)}

    decisions = classify_decisions(inclusive, qual)
    if wall_summary["drift_half_separation_wall"] and decisions["t120"] != "WITHHELD":
        decisions = {
            "t120": "WITHHELD",
            "t124": "WITHHELD",
            "reason": "first-half vs second-half complete separation on unprofiled wall",
        }

    summary = {
        "passes": PASSES,
        "rounds": ROUNDS,
        "rounds_sha256": rounds_sha,
        "wall": wall_summary,
        "qualification": qual,
        "inclusive": inclusive,
        "inclusive_pooled": pooled_inclusive,
        "inclusive_attribution_bounds": attr_bounds,
        "flat_diagnostic": flat,
        "total_stat_diagnostic": total,
        "l3_diagnostics": l3_diag,
        "decisions": decisions,
    }
    write_json(out / "score.json", summary)
    write_rounds_csv(out, records)

    if decisions["t120"] == "WITHHELD":
        line = (
            f"WITHHELD ({decisions.get('reason', 'unqualified')}); "
            f"K4 wall/pass {wall_summary['wall_ms_per_pass']['median']:.2f} ms"
        )
    else:
        a_med = inclusive["a"]["median"]
        a_lo, a_hi = inclusive["a"]["interval"]
        line = (
            f"K4 inclusive a = {a_med:.2f} [{a_lo:.2f}, {a_hi:.2f}] Ir/L2-miss "
            f"(T120: {decisions['t120']}, T124: {decisions['t124']}); "
            f"wall/pass {wall_summary['wall_ms_per_pass']['median']:.2f} ms"
        )
    (out / "outcome.txt").write_text(line + "\n")
    return summary


if __name__ == "__main__":
    reduce_runs(Path(sys.argv[1]).resolve())
