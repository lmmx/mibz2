#!/usr/bin/env python3
"""Score paired interleaved rounds from raw JSONL against the frozen PROTOCOL.md rule."""

import json
import math
import pathlib
import statistics
import sys

# Two-sided 95% t critical values for df = 1..30
T_CRIT_95 = {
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
    16: 2.120,
    17: 2.110,
    18: 2.101,
    19: 2.093,
    20: 2.086,
}


def paired_ratio(cand: list[float], ctrl: list[float]) -> tuple[float, float, float, int]:
    """Compute paired geometric mean ratio, 95% t-interval, and win count."""
    assert len(cand) == len(ctrl) and len(cand) >= 2
    n = len(cand)
    logs = [math.log(c / q) for c, q in zip(cand, ctrl)]
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T_CRIT_95.get(n - 1, 1.96)
    lo = math.exp(mean - t * se)
    hi = math.exp(mean + t * se)
    wins = sum(1 for c, q in zip(cand, ctrl) if c < q)
    return math.exp(mean), lo, hi, wins


def score_file(path: pathlib.Path, label: str) -> dict:
    """Score one paired-round JSONL file against control arm Q."""
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    by_arm: dict[str, dict[int, dict]] = {}
    for r in rows:
        by_arm.setdefault(r["arm"], {})[r["round"]] = r
    arms = sorted(
        by_arm.keys(),
        key=lambda a: (
            ["Q", "A", "B", "C", "D", "R"].index(a) if a in ["Q", "A", "B", "C", "D", "R"] else 99
        ),
    )
    rounds = sorted(by_arm["Q"].keys())
    n = len(rounds)
    out_bytes = by_arm["Q"][rounds[0]]["bytes"]

    print(f"\n=== {label} (n={n} paired rounds, {out_bytes:,} B) ===")
    print(
        f"{'Arm':<4} {'med_api_ms':>10} {'api_ratio [95% CI]':>26} {'wins':>5} {'med_cpu_s':>10} {'cpu_ratio [95% CI]':>26} {'med_sys_s':>10} {'ns/B(cpu)':>10} {'med_flt':>9} {'HWM_MiB':>8}"
    )
    summary = {}
    q_api = [by_arm["Q"][r]["api_ms"] for r in rounds]
    q_cpu = [by_arm["Q"][r]["cpu_s"] for r in rounds]
    q_flt = statistics.median([by_arm["Q"][r]["minflt"] for r in rounds])
    q_hwm = statistics.median([by_arm["Q"][r].get("vm_hwm_kib", 0) for r in rounds])

    for arm in arms:
        a_api = [by_arm[arm][r]["api_ms"] for r in rounds]
        a_cpu = [by_arm[arm][r]["cpu_s"] for r in rounds]
        a_sys = [by_arm[arm][r]["sys_s"] for r in rounds]
        a_flt = [by_arm[arm][r]["minflt"] for r in rounds]
        a_hwm = [by_arm[arm][r].get("vm_hwm_kib", 0) for r in rounds]
        med_api = statistics.median(a_api)
        med_cpu = statistics.median(a_cpu)
        med_sys = statistics.median(a_sys)
        med_flt = statistics.median(a_flt)
        med_hwm = statistics.median(a_hwm)
        ns_b = (med_cpu * 1e9) / out_bytes
        if arm == "Q":
            print(
                f"{arm:<4} {med_api:10.2f} {'1.0000 (control)':>26} {'-':>5} {med_cpu:10.4f} {'1.0000 (control)':>26} {med_sys:10.4f} {ns_b:10.4f} {med_flt:9.0f} {med_hwm / 1024:8.1f}"
            )
            summary[arm] = {
                "med_api_ms": med_api,
                "med_cpu_s": med_cpu,
                "med_sys_s": med_sys,
                "ns_b": ns_b,
                "med_flt": med_flt,
                "med_hwm_kib": med_hwm,
            }
        else:
            ag, alo, ahi, aw = paired_ratio(a_api, q_api)
            cg, clo, chi, cw = paired_ratio(a_cpu, q_cpu)
            print(
                f"{arm:<4} {med_api:10.2f} {ag:7.4f} [{alo:6.4f}, {ahi:6.4f}] {aw:>2}/{n:<2} "
                f"{med_cpu:10.4f} {cg:7.4f} [{clo:6.4f}, {chi:6.4f}] {med_sys:10.4f} {ns_b:10.4f} {med_flt:9.0f} {med_hwm / 1024:8.1f}"
            )
            summary[arm] = {
                "med_api_ms": med_api,
                "api_gm": ag,
                "api_lo": alo,
                "api_hi": ahi,
                "api_wins": aw,
                "med_cpu_s": med_cpu,
                "cpu_gm": cg,
                "cpu_lo": clo,
                "cpu_hi": chi,
                "cpu_wins": cw,
                "med_sys_s": med_sys,
                "ns_b": ns_b,
                "med_flt": med_flt,
                "flt_ratio": med_flt / q_flt if q_flt else 1.0,
                "med_hwm_kib": med_hwm,
                "hwm_ratio": med_hwm / q_hwm if q_hwm else 1.0,
            }
    return summary


def main() -> None:
    """CLI entry point to score one or more JSONL files."""
    for arg in sys.argv[1:]:
        p = pathlib.Path(arg)
        score_file(p, p.stem)


if __name__ == "__main__":
    main()
