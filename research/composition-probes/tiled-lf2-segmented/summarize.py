#!/usr/bin/env python3
"""Summarize paired benchmark TSVs (1T and 2T) with exact 95% paired log-t CIs and phase splits."""
import csv
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

# Two-sided 95% t-critical values for df = 1..30
T_CRIT_95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447,
    7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179,
    13: 2.160, 14: 2.145, 15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101,
    19: 2.093, 20: 2.086, 25: 2.060, 30: 2.042,
}


def t_crit(df: int) -> float:
    if df in T_CRIT_95:
        return T_CRIT_95[df]
    return 1.96 if df > 30 else T_CRIT_95[max(k for k in T_CRIT_95 if k <= df)]


def paired_ratio_ci(xs, ys):
    """Paired geometric mean ratio xs/ys with 95% log-t CI."""
    logs = [math.log(x / y) for x, y in zip(xs, ys) if x > 0 and y > 0]
    n = len(logs)
    if n < 2:
        gm = math.exp(logs[0]) if logs else float("nan")
        return gm, gm, gm
    mean = sum(logs) / n
    var = sum((v - mean) ** 2 for v in logs) / (n - 1)
    se = math.sqrt(var / n)
    tc = t_crit(n - 1)
    return math.exp(mean), math.exp(mean - tc * se), math.exp(mean + tc * se)


def zero_overlap(xs, ys):
    if max(xs) < min(ys):
        return "FAST"
    if min(xs) > max(ys):
        return "SLOW"
    return "OVLP"


def summarize_1t(path: Path):
    rows = list(csv.DictReader(path.open(), delimiter="\t"))
    by_cell = defaultdict(lambda: defaultdict(list))
    nbytes_cell = {}
    reps_cell = {}
    for r in rows:
        key = (r["build"], r["cache"], r["corpus"])
        arm = r["arm"]
        by_cell[key][arm].append(
            (
                int(r["round"]),
                int(r["cpu_ns"]),
                int(r["wall_ns"]),
                int(r["c_wall_ns"]),
                int(r["e_wall_ns"]),
                int(r["vm_hwm_kib"]),
            )
        )
        nbytes_cell[key] = int(r["n_bytes"])
        reps_cell[key] = int(r["reps"])

    for key in sorted(by_cell):
        build, cache, corpus = key
        nb = nbytes_cell[key]
        reps = reps_cell[key]
        arms = by_cell[key]
        c0_rows = sorted(arms.get("c0_ship_seg_rle_crc", []))
        c1_rows = sorted(arms.get("c1_safe_lf1_32l_fused", []))
        c0_cpu = [x[1] for x in c0_rows]
        c1_cpu = [x[1] for x in c1_rows]
        c0_sp = (max(c0_cpu) / min(c0_cpu)) if c0_cpu and min(c0_cpu) > 0 else float("inf")
        c1_sp = (max(c1_cpu) / min(c1_cpu)) if c1_cpu and min(c1_cpu) > 0 else float("inf")
        valid = "VALID" if c0_sp <= 1.25 and c1_sp <= 1.25 else "VOID"
        print(
            f"\n=== {build} | {cache} | {corpus} (reps={reps}, n_total={nb/1e6:.2f}MB, "
            f"c0_sp={c0_sp:.3f}, c1_sp={c1_sp:.3f} => {valid}) ==="
        )
        print(
            f"{'arm':<24} {'cpu_ms':>7} {'sp':>5} {'ns/B':>5} {'C_ms':>6} {'ER_ms':>6} "
            f"{'vs_C0 [CI]':>22} {'zo0':>4} {'vs_C1 [CI]':>22} {'zo1':>4}"
        )
        for arm in arms:
            arows = sorted(arms[arm])
            cpus = [x[1] for x in arows]
            cwalls = [x[3] for x in arows]
            ewalls = [x[4] for x in arows]
            med_cpu = statistics.median(cpus) / 1e6
            sp = max(cpus) / min(cpus) if min(cpus) > 0 else float("inf")
            nsb = statistics.median(cpus) / nb
            med_c = statistics.median(cwalls) / 1e6
            med_e = statistics.median(ewalls) / 1e6
            if c0_cpu and len(c0_cpu) == len(cpus):
                g0, lo0, hi0 = paired_ratio_ci(cpus, c0_cpu)
                zo0 = zero_overlap(cpus, c0_cpu)
                s0 = f"{g0:.3f} [{lo0:.3f},{hi0:.3f}]"
            else:
                s0, zo0 = "n/a", "-"
            if c1_cpu and len(c1_cpu) == len(cpus):
                g1, lo1, hi1 = paired_ratio_ci(cpus, c1_cpu)
                zo1 = zero_overlap(cpus, c1_cpu)
                s1 = f"{g1:.3f} [{lo1:.3f},{hi1:.3f}]"
            else:
                s1, zo1 = "n/a", "-"
            print(
                f"{arm:<24} {med_cpu:7.1f} {sp:5.3f} {nsb:5.2f} {med_c:6.1f} {med_e:6.1f} "
                f"{s0:>22} {zo0:>4} {s1:>22} {zo1:>4}"
            )


def summarize_2t(path: Path):
    rows = list(csv.DictReader(path.open(), delimiter="\t"))
    by_cell = defaultdict(lambda: defaultdict(list))
    nbytes_cell = {}
    for r in rows:
        key = (r["build"], r["corpus"])
        by_cell[key][r["arm"]].append(
            (int(r["round"]), int(r["wall_ns"]), int(r["sum_cpu_ns"]), int(r["vm_hwm_kib"]))
        )
        nbytes_cell[key] = int(r["n_bytes_total"])

    for key in sorted(by_cell):
        build, corpus = key
        nb = nbytes_cell[key]
        arms = by_cell[key]
        c0_rows = sorted(arms.get("c0_ship_seg_rle_crc", []))
        c1_rows = sorted(arms.get("c1_safe_lf1_32l_fused", []))
        c0_cpu = [x[2] for x in c0_rows]
        c0_wall = [x[1] for x in c0_rows]
        c1_cpu = [x[2] for x in c1_rows]
        print(f"\n=== 2T CONCURRENT | {build} | {corpus} (total={nb/1e6:.2f}MB) ===")
        print(
            f"{'arm':<24} {'wall_ms':>7} {'cpu_ms':>7} {'ns/B':>5} "
            f"{'cpu/C0 [CI]':>22} {'wall/C0 [CI]':>22} {'cpu/C1 [CI]':>22} {'HWM_MiB':>7}"
        )
        for arm in arms:
            arows = sorted(arms[arm])
            walls = [x[1] for x in arows]
            cpus = [x[2] for x in arows]
            hwm = statistics.median(x[3] for x in arows) / 1024.0
            mw = statistics.median(walls) / 1e6
            mc = statistics.median(cpus) / 1e6
            nsb = statistics.median(cpus) / nb
            g0c, lo0c, hi0c = paired_ratio_ci(cpus, c0_cpu)
            g0w, lo0w, hi0w = paired_ratio_ci(walls, c0_wall)
            g1c, lo1c, hi1c = paired_ratio_ci(cpus, c1_cpu)
            print(
                f"{arm:<24} {mw:7.1f} {mc:7.1f} {nsb:5.2f} "
                f"{g0c:.3f} [{lo0c:.3f},{hi0c:.3f}] "
                f"{g0w:.3f} [{lo0w:.3f},{hi0w:.3f}] "
                f"{g1c:.3f} [{lo1c:.3f},{hi1c:.3f}] {hwm:7.1f}"
            )


if __name__ == "__main__":
    mode = sys.argv[1]
    p = Path(sys.argv[2])
    if mode == "1t":
        summarize_1t(p)
    elif mode == "2t":
        summarize_2t(p)
    else:
        raise SystemExit(f"unknown mode {mode}")
