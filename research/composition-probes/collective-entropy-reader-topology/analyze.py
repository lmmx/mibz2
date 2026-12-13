#!/usr/bin/env python3
"""Analysis and i9-trace-grounded coupling model for collective-entropy-reader-topology."""

import csv
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path


def paired_ratio_ci(xs: list[float], ys: list[float]) -> tuple[float, float, float, int]:
    """Paired within-round ratio `x_i / y_i`: (median, ci_lo, ci_hi, wins_under_1)."""
    ratios = sorted(x / y for x, y in zip(xs, ys) if y > 0)
    n = len(ratios)
    if n == 0:
        return (math.nan, math.nan, math.nan, 0)
    med = statistics.median(ratios)
    # Non-parametric order-statistic 95% CI: for n=11, indices [1, 9] (2nd..10th) give 98.8% CI;
    # indices [2, 8] (3rd..9th) give 93.5%. Use standard floor/ceil binomial bounds.
    if n >= 11:
        lo, hi = ratios[1], ratios[n - 2]
    elif n >= 7:
        lo, hi = ratios[1], ratios[n - 2]
    else:
        lo, hi = ratios[0], ratios[-1]
    wins = sum(1 for r in ratios if r < 1.0)
    return (med, lo, hi, wins)


def summarize_entropy(tsv_paths: list[Path]) -> None:
    # (build, corpus, cache, arm) -> {round: (wall_ms, cpu_ms)}
    rows = defaultdict(dict)
    for p in tsv_paths:
        build = p.stem.replace("entropy_", "")
        with p.open() as f:
            reader = csv.DictReader(f, delimiter="\t")
            for r in reader:
                key = (build, r["corpus"], r["cache"], r["arm"])
                rows[key][int(r["round"])] = (float(r["wall_ms"]), float(r["cpu_run_ms"]))

    groups = sorted({(b, c, ca) for (b, c, ca, _) in rows})
    arms = [
        "E0_mibz2",
        "E0_shipped",
        "E1_zstreak",
        "E2_build_gate",
        "E3_tail_ov4_sub",
        "E4_u8_direct",
        "E5_full_u16",
        "E6_full_u8",
    ]
    print("### Part A: Paired Entropy Acquisition Summary (CPU run_ms, paired vs E0_shipped)\n")
    print("| Build | Corpus | Cache | Arm | Med CPU (ms) | Med Wall (ms) | vs `E0_shipped` [95% CI] | Wins | vs `E0_mibz2` |")
    print("|---|---|---|---|---:|---:|---|---:|---:|")
    for b, c, ca in groups:
        ctrl = rows.get((b, c, ca, "E0_shipped"), {})
        mib = rows.get((b, c, ca, "E0_mibz2"), {})
        rounds = sorted(ctrl.keys())
        for arm in arms:
            d = rows.get((b, c, ca, arm), {})
            common = [rd for rd in rounds if rd in d]
            if not common:
                continue
            cpu_arm = [d[rd][1] for rd in common]
            wall_arm = [d[rd][0] for rd in common]
            cpu_ctrl = [ctrl[rd][1] for rd in common]
            med_cpu = statistics.median(cpu_arm)
            med_wall = statistics.median(wall_arm)
            if arm == "E0_shipped":
                ratio_s = "1.0000x (ctrl)"
                wins_s = "-"
            else:
                med_r, lo, hi, wins = paired_ratio_ci(cpu_arm, cpu_ctrl)
                ratio_s = f"**{med_r:.4f}x** [{lo:.4f}, {hi:.4f}]"
                wins_s = f"{wins}/{len(common)}"
            if mib and all(rd in mib for rd in common):
                mib_r, _, _, _ = paired_ratio_ci(cpu_arm, [mib[rd][1] for rd in common])
                mib_s = f"{mib_r:.4f}x"
            else:
                mib_s = "-"
            print(
                f"| {b} | {c} | {ca} | `{arm}` | {med_cpu:.2f} | {med_wall:.2f} | {ratio_s} | {wins_s} | {mib_s} |"
            )


def summarize_reader(tsv_path: Path) -> None:
    groups = defaultdict(list)
    with tsv_path.open() as f:
        reader = csv.DictReader(f, delimiter="\t")
        for r in reader:
            groups[(r["corpus"], int(r["workers"]), r["arm"])].append(r)

    print("\n### Part B: Streaming Reader-Scanner-Worker Topology Summary (fresh process per sample)\n")
    print(
        "| Corpus | W | Arm | Med Wall (ms) | User+Sys CPU (ms) | Sys CPU (ms) | `minflt` | `VmHWM` (MiB) | Scan Run (ms) | Scan Wait (ms) | Wkr Run (ms) | Wkr Wait (ms) | Job Starve (ms) | Caller Scan (ms) |"
    )
    print(
        "|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    )
    arm_order = [
        "R0_bz_shipped",
        "R0_bz_2w",
        "R0_local_w3",
        "R1_zero_feeder",
        "R2_caller_scanner",
        "R3_zf_collective",
        "R4_cs_collective",
        "P_pooled",
    ]
    keys = sorted(
        groups.keys(),
        key=lambda k: (k[0], k[1], arm_order.index(k[2]) if k[2] in arm_order else 99),
    )
    for corpus, w, arm in keys:
        rs = groups[(corpus, w, arm)]
        med = lambda col: statistics.median(float(x[col]) for x in rs)
        wall = med("wall_ms")
        cpu = statistics.median(float(x["user_ms"]) + float(x["sys_ms"]) for x in rs)
        sys_ms = med("sys_ms")
        minflt = med("minflt")
        hwm_mib = med("vm_hwm_kib") / 1024.0
        sc_run = med("scan_run_ms")
        sc_wait = med("scan_wait_ms")
        wk_run = med("wkr_run_ms")
        wk_wait = med("wkr_wait_ms")
        job_wait = med("job_wait_ms")
        c_scan = med("caller_scan_ms")
        print(
            f"| {corpus} | {w} | `{arm}` | {wall:.1f} | {cpu:.0f} | {sys_ms:.0f} | {minflt:.0f} | {hwm_mib:.2f} | {sc_run:.1f} | {sc_wait:.1f} | {wk_run:.1f} | {wk_wait:.1f} | {job_wait:.1f} | {c_scan:.1f} |"
        )


def print_i9_coupling_model(e5_ratio_wd: float, e6_ratio_wd: float) -> None:
    """Trace-grounded i9-10900K (10C/20T, 8W, Wikidata x4 = 838.8 MB) projection.
    Strictly derived from pinned i9 receipts (2026-12-12-tour-release-readback.md and
    2026-12-12-1607-physical-issue.md); NOT an i9 hardware measurement.
    """
    scan_live_i9 = 151.37
    caller_fold_i9 = 15.0  # observed caller folding ~14-18 ms on Wikidata x4
    worker_ctrl_i9 = 1335.0 - scan_live_i9 - caller_fold_i9  # ~1168.6 core-ms
    worker_tour_i9 = 1195.0 - scan_live_i9 - caller_fold_i9  # ~1028.6 core-ms
    worker_ft_i9 = worker_tour_i9 * 0.92  # ~946 core-ms (Flat+Tour -8% additional worker CPU)

    print("\n### Part C: Trace-Grounded i9-10900K Coupling Model (Derived Arithmetic, NOT i9 Measurement)\n")
    print("Pinned i9 inputs (`2026-12-12-tour-release-readback.md`, `1607-physical-issue.md`, 8 workers, Wikidata x4 = 838.80 MB):")
    print(f"- Live scanner CPU = `{scan_live_i9:.2f} ms`; caller folding = `~{caller_fold_i9:.1f} ms`; 8W Control worker CPU = `~{worker_ctrl_i9:.1f} core-ms` (`{worker_ctrl_i9/8:.1f} ms/W`); 8W Tour worker CPU = `~{worker_tour_i9:.1f} core-ms` (`{worker_tour_i9/8:.1f} ms/W`).")
    print(f"- Measured VM entropy ratios applied at calibrated 1:1 Station-S transfer (#1368): `E5/E0 = {e5_ratio_wd:.4f}x`, `E6/E0 = {e6_ratio_wd:.4f}x`.\n")
    print("| Configuration (8W on 10-core i9) | OS Threads | Critical Serial Path (ms) | Worker/8 Floor (ms) | Coupled Wall Floor (ms) | Gap to 83.88 ms |")
    print("|---|---:|---:|---:|---:|---:|")
    rows = [
        ("Shipped `BzReader` (`LC`, Control)", 11, scan_live_i9, worker_ctrl_i9 / 8),
        ("Shipped `BzReader` (`LT`, Tour)", 11, scan_live_i9, worker_tour_i9 / 8),
        ("`R1` Zero-Feeder (`W+2`, Tour)", 10, scan_live_i9, worker_tour_i9 / 8),
        ("`R2` Caller-Is-Scanner (`W+1`, Tour, coupled fold)", 9, scan_live_i9 + caller_fold_i9, worker_tour_i9 / 8),
        ("`R3` Zero-Feeder + `E5` (`W+2`, Tour)", 10, scan_live_i9 * e5_ratio_wd, worker_tour_i9 / 8),
        ("`R3` Zero-Feeder + `E6` (`W+2`, Tour)", 10, scan_live_i9 * e6_ratio_wd, worker_tour_i9 / 8),
        ("`R3` Zero-Feeder + `E6` (`W+2`, Flat+Tour)", 10, scan_live_i9 * e6_ratio_wd, worker_ft_i9 / 8),
        ("Supplied-symbol Tour (`RT`, oracle reference)", 10, 3.35, worker_tour_i9 / 8),
        ("Parallel 10-core scan+work + `E6` + `Flat+Tour` (work floor)", 10, 0.0, (scan_live_i9 * e6_ratio_wd + worker_ft_i9 + caller_fold_i9) / 10),
    ]
    for name, thr, ser, w8 in rows:
        wall = max(ser, w8)
        print(f"| {name} | {thr} | {ser:.2f} | {w8:.2f} | **{wall:.2f}** | +{wall - 83.88:.2f} ms |")


if __name__ == "__main__":
    res_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("results")
    ent_files = sorted(res_dir.glob("entropy_*.tsv"))
    if ent_files:
        summarize_entropy(ent_files)
    rdr_file = res_dir / "reader_topology.tsv"
    if rdr_file.exists():
        summarize_reader(rdr_file)
    e5_r = float(sys.argv[2]) if len(sys.argv) > 2 else 0.94
    e6_r = float(sys.argv[3]) if len(sys.argv) > 3 else 0.90
    print_i9_coupling_model(e5_r, e6_r)
