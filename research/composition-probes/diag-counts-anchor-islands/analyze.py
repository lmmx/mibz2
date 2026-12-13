#!/usr/bin/env python3
"""Analyse Stage 1 structural census and Stage 2 7-round paired timing TSVs."""

import csv
import statistics
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def load_tsv(path: Path):
    with path.open(encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(xs):
    return statistics.median(xs)


def paired_ratio_ci(num_by_round: dict, den_by_round: dict):
    rounds = sorted(set(num_by_round) & set(den_by_round))
    ratios = sorted(num_by_round[r] / den_by_round[r] for r in rounds)
    n = len(ratios)
    m = statistics.median(ratios)
    # 2nd and 6th order statistics for n = 7 (0-indexed: 1 and n-2)
    lo = ratios[1] if n >= 5 else ratios[0]
    hi = ratios[-2] if n >= 5 else ratios[-1]
    wins = sum(1 for r in ratios if r < 1.0)
    return m, lo, hi, wins, n


def main():
    q1 = load_tsv(RES / "q1_rounds.tsv")
    q2 = load_tsv(RES / "q2_rounds.tsv")
    ledger = load_tsv(RES / "ledger_rounds.tsv")
    stages = load_tsv(RES / "stage_dissection.tsv")
    ref = load_tsv(RES / "ref_3053_build.tsv")[0]
    sweep = load_tsv(RES / "census_sweep.tsv")

    print("=== Q1: SPARSE-COUNT & EXTENT ACQUISITION (ALL 431 BLOCKS, 7 ROUNDS) ===")
    q1_cpu = {}
    q1_wall = {}
    for row in q1:
        arm = row["arm"]
        r = int(row["round"])
        q1_cpu.setdefault(arm, {})[r] = int(row["cpu_ns"]) / 1e6
        q1_wall.setdefault(arm, {})[r] = int(row["wall_ns"]) / 1e6

    for arm in ["unrle_shipped", "full_run_index", "diag_extent", "diag_full"]:
        cm = med(q1_cpu[arm].values())
        wm = med(q1_wall[arm].values())
        r_unrle = paired_ratio_ci(q1_cpu[arm], q1_cpu["unrle_shipped"])
        r_idx = paired_ratio_ci(q1_cpu[arm], q1_cpu["full_run_index"])
        print(
            f"  {arm:16s} cpu={cm:7.2f} ms  wall={wm:7.2f} ms  "
            f"vs unrle={r_unrle[0]:.3f} [{r_unrle[1]:.3f}, {r_unrle[2]:.3f}]  "
            f"vs full_idx={r_idx[0]:.4f} ({1.0/r_idx[0]:.2f}x faster)"
        )

    print("\n=== Q2: 233 OPEN BLOCKS END-TO-END (FROM RUNS TO VERIFIED OUTPUT + CRC, 7 ROUNDS) ===")
    q2_cpu = {}
    q2_wall = {}
    for row in q2:
        arm = row["arm"]
        r = int(row["round"])
        q2_cpu.setdefault(arm, {})[r] = int(row["total_cpu_ns"]) / 1e6
        q2_wall.setdefault(arm, {})[r] = int(row["total_wall_ns"]) / 1e6

    for arm in [
        "Stock",
        "A_direct",
        "B_anchor_k8",
        "B_anchor_k4",
        "B_anchor_k1",
        "B_anchor_l8",
        "C_anchor_tape",
        "R_ref_tape_eval",
    ]:
        cm = med(q2_cpu[arm].values())
        wm = med(q2_wall[arm].values())
        r_st = paired_ratio_ci(q2_cpu[arm], q2_cpu["Stock"])
        r_w = paired_ratio_ci(q2_wall[arm], q2_wall["Stock"])
        print(
            f"  {arm:16s} cpu={cm:7.2f} ms  wall={wm:7.2f} ms  "
            f"cpu/Stock={r_st[0]:.4f} [{r_st[1]:.4f}, {r_st[2]:.4f}] ({r_st[3]}/{r_st[4]})  "
            f"wall/Stock={r_w[0]:.4f} [{r_w[1]:.4f}, {r_w[2]:.4f}]"
        )

    ref_cpu_ms = int(ref["cpu_ns"]) / 1e6
    ref_wall_ms = int(ref["wall_ns"]) / 1e6
    ref_mb = int(ref["tape_bytes"]) / 1e6
    print(
        f"\n  Ref #3053 build (1 pass, 233 Open): cpu={ref_cpu_ms:.2f} ms  wall={ref_wall_ms:.2f} ms  "
        f"tape={ref_mb:.2f} MB  ops={ref['tape_ops']}  stops={ref['tape_stops']}"
    )

    print("\n=== STAGE-BY-STAGE DISSECTION (3 REPS MEDIAN, WALL ms, 233 OPEN BLOCKS) ===")
    st_by_arm = {}
    for row in stages:
        st_by_arm.setdefault(row["arm"], []).append(row)
    print(f"  {'Arm':16s} {'Diag':>7s} {'Open':>8s} {'Contract':>9s} {'Emit/RLE':>9s} {'CRC':>7s} {'Sum':>8s}")
    for arm in [
        "Stock",
        "A_direct",
        "B_anchor_k8",
        "B_anchor_k4",
        "B_anchor_k1",
        "B_anchor_l8",
        "C_anchor_tape",
        "R_ref_tape_eval",
    ]:
        rows = st_by_arm[arm]
        d = med([int(r["diag_ns"]) / 1e6 for r in rows])
        o = med([int(r["open_ns"]) / 1e6 for r in rows])
        c = med([int(r["contract_ns"]) / 1e6 for r in rows])
        e = med([int(r["emit_ns"]) / 1e6 for r in rows])
        cr = med([int(r["crc_ns"]) / 1e6 for r in rows])
        tot = med([int(r["total_ns"]) / 1e6 for r in rows])
        print(f"  {arm:16s} {d:7.2f} {o:8.2f} {c:9.2f} {e:9.2f} {cr:7.2f} {tot:8.2f}")

    # Compute CPU-consistent Tape acquisition & evaluation breakdown by scaling stage shares to median CPU
    c_tot_cpu = med(q2_cpu["C_anchor_tape"].values())
    r_eval_cpu = med(q2_cpu["R_ref_tape_eval"].values())
    c_stage_acq_wall = med([int(r["diag_ns"]) + int(r["open_ns"]) + int(r["contract_ns"]) for r in st_by_arm["C_anchor_tape"]]) / 1e6
    c_stage_tot_wall = med([int(r["total_ns"]) for r in st_by_arm["C_anchor_tape"]]) / 1e6
    c_acq_cpu_est = c_tot_cpu * (c_stage_acq_wall / c_stage_tot_wall)
    c_eval_cpu_est = c_tot_cpu - c_acq_cpu_est
    print(f"\n  C_anchor_tape acquisition (CPU est from stage share): {c_acq_cpu_est:.2f} ms vs Ref #3053 {ref_cpu_ms:.2f} ms = {ref_cpu_ms/c_acq_cpu_est:.2f}x faster")
    print(f"  C_anchor_tape eval+CRC (CPU est): {c_eval_cpu_est:.2f} ms vs R_ref_tape_eval {r_eval_cpu:.2f} ms")

    rescue_path = RES / "rescue_rounds.tsv"
    if rescue_path.exists():
        print("\n=== RESCUE 1 & 2 (7 SHUFFLED ROUNDS, 233 OPEN BLOCKS) ===")
        rq = load_tsv(rescue_path)
        rq_cpu = {}
        rq_wall = {}
        for row in rq:
            arm = row["arm"]
            r = int(row["round"])
            rq_cpu.setdefault(arm, {})[r] = int(row["total_cpu_ns"]) / 1e6
            rq_wall.setdefault(arm, {})[r] = int(row["total_wall_ns"]) / 1e6
        for arm in ["Stock", "R1_fused_direct", "R2_tagged_k4", "R2_tagged_k8", "R2_tagged_k12", "R2_tagged_tape"]:
            cm = med(rq_cpu[arm].values())
            wm = med(rq_wall[arm].values())
            r_st = paired_ratio_ci(rq_cpu[arm], rq_cpu["Stock"])
            r_w = paired_ratio_ci(rq_wall[arm], rq_wall["Stock"])
            print(
                f"  {arm:16s} cpu={cm:7.2f} ms  wall={wm:7.2f} ms  "
                f"cpu/Stock={r_st[0]:.4f} [{r_st[1]:.4f}, {r_st[2]:.4f}] ({r_st[3]}/{r_st[4]})  "
                f"wall/Stock={r_w[0]:.4f} [{r_w[1]:.4f}, {r_w[2]:.4f}]"
            )
        rs = load_tsv(RES / "rescue_stages.tsv")
        rs_by = {}
        for row in rs:
            rs_by.setdefault(row["arm"], []).append(row)
        print("\n=== RESCUE STAGE DISSECTION (3 REPS MEDIAN, WALL ms, 233 OPEN BLOCKS) ===")
        print(f"  {'Arm':16s} {'FusedOpen':>10s} {'Contract':>9s} {'Emit/RLE':>9s} {'CRC':>7s} {'Sum':>8s}")
        for arm in ["Stock", "R1_fused_direct", "R2_tagged_k8", "R2_tagged_tape"]:
            rows = rs_by[arm]
            o = med([int(r["fused_open_ns"]) / 1e6 for r in rows])
            c = med([int(r["contract_ns"]) / 1e6 for r in rows])
            e = med([int(r["emit_ns"]) / 1e6 for r in rows])
            cr = med([int(r["crc_ns"]) / 1e6 for r in rows])
            tot = med([int(r["total_ns"]) / 1e6 for r in rows])
            print(f"  {arm:16s} {o:10.2f} {c:9.2f} {e:9.2f} {cr:7.2f} {tot:8.2f}")
        rt_tot_cpu = med(rq_cpu["R2_tagged_tape"].values())
        rt_acq_wall = med([int(r["fused_open_ns"]) + int(r["contract_ns"]) for r in rs_by["R2_tagged_tape"]]) / 1e6
        rt_tot_wall = med([int(r["total_ns"]) for r in rs_by["R2_tagged_tape"]]) / 1e6
        rt_acq_cpu = rt_tot_cpu * (rt_acq_wall / rt_tot_wall)
        print(f"\n  R2_tagged_tape acquisition (CPU est): {rt_acq_cpu:.2f} ms vs Ref #3053 {ref_cpu_ms:.2f} ms = {ref_cpu_ms/rt_acq_cpu:.2f}x faster")

    print("\n=== Q3: COMPLETE 431-BLOCK ACQUISITION-TO-DELIVERY LEDGER (MEDIAN CPU ms) ===")
    led_cpu = {}
    for row in ledger:
        led_cpu.setdefault(row["stage"], []).append(int(row["cpu_ns"]) / 1e6)
    scan_ms = med(led_cpu["upstream_scan"])
    mtf_ms = med(led_cpu["upstream_mtf"])
    non_open_ms = med(led_cpu["non_open_198"])
    base_fixed = scan_ms + mtf_ms + non_open_ms
    print(f"  upstream_scan (431 blks):  {scan_ms:7.2f} ms")
    print(f"  upstream_mtf  (431 blks):  {mtf_ms:7.2f} ms")
    print(f"  non_open_198  (198 blks):  {non_open_ms:7.2f} ms")
    print(f"  Fixed non-Open/upstream:   {base_fixed:7.2f} ms")
    print("  Total 431-block paid decode (Scan + MTF + Non-Open-198 + Open-233):")
    stock_tot = base_fixed + med(q2_cpu["Stock"].values())
    for arm in ["Stock", "A_direct", "B_anchor_k8", "B_anchor_k4", "B_anchor_k1", "B_anchor_l8", "C_anchor_tape"]:
        tot = base_fixed + med(q2_cpu[arm].values())
        print(f"    {arm:16s} {tot:7.2f} ms  ({tot/stock_tot:.4f}x Stock, {209.700196 / (tot / 1000.0):6.1f} MB/s 1T)")
    ref_tot = base_fixed + ref_cpu_ms + med(q2_cpu["R_ref_tape_eval"].values())
    print(f"    {'R_ref_tape_full':16s} {ref_tot:7.2f} ms  ({ref_tot/stock_tot:.4f}x Stock, {209.700196 / (ref_tot / 1000.0):6.1f} MB/s 1T)")

    print("\n=== PEAK PER-BLOCK SCRATCH (STRUCTURAL SWEEP) ===")
    for row in sweep:
        print(
            f"  LIMIT={row['limit']:2s} L_min={row['l_min']:2s}: m/|S|={row['reduction_x']}x  "
            f"peak_anc={int(row['peak_blk_anchors_b'])/1024:.1f} KiB  "
            f"peak_lit={int(row['peak_blk_lit_b'])/1024:.1f} KiB  "
            f"tape={int(row['tape_total_b'])/1e6:.2f} MB  ops={row['tape_ops']}"
        )


if __name__ == "__main__":
    main()
