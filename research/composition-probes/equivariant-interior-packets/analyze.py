#!/usr/bin/env python3
"""Deterministic paired statistical analysis for equivariant-interior-packets raw TSVs."""

import csv
import math
import random
import statistics
import sys
from collections import defaultdict
from pathlib import Path


def bootstrap_median_ci(vals, n_boot=2000, seed=42):
    rng = random.Random(seed)
    n = len(vals)
    if n == 0:
        return (math.nan, math.nan, math.nan)
    med = statistics.median(vals)
    if n == 1:
        return (med, med, med)
    boots = []
    for _ in range(n_boot):
        sample = [vals[rng.randrange(n)] for _ in range(n)]
        boots.append(statistics.median(sample))
    boots.sort()
    lo = boots[int(0.025 * n_boot)]
    hi = boots[int(0.975 * n_boot) - 1]
    return (med, lo, hi)


def analyze_m1(path: Path):
    rows = list(csv.DictReader(path.open(), delimiter="\t"))
    by_key = defaultdict(dict)
    for r in rows:
        by_key[(r["corpus"], r["split"], int(r["round"]))][r["arm"]] = r

    corpora = sorted({(r["corpus"], r["split"]) for r in rows})
    arms = ["M1_1t_p16k", "M1_1t_p8k", "M1_2t_p16k"]
    print("## M1 Summary (MTF + Reconcile + LF)")
    print(
        "| Corpus | Split | Arm | Wall ms | CPU ms | MTF ms | Rec ms | LF ms | vs AVX2 wall [95% CI] | vs Scalar wall [95% CI] | vs AVX2 CPU |"
    )
    print("|---|---|---|---:|---:|---:|---:|---:|---|---|---|")
    for corp, split in corpora:
        rounds = sorted(rnd for (c, s, rnd) in by_key if c == corp and s == split)
        for ctrl_name in ("C_prod_avx2", "C_prod_scalar"):
            cw = [float(by_key[(corp, split, rnd)][ctrl_name]["wall_ms"]) for rnd in rounds]
            cc = [float(by_key[(corp, split, rnd)][ctrl_name]["proc_cpu_ms"]) for rnd in rounds]
            cm = [float(by_key[(corp, split, rnd)][ctrl_name]["mtf_ms"]) for rnd in rounds]
            cl = [float(by_key[(corp, split, rnd)][ctrl_name]["lf_ms"]) for rnd in rounds]
            print(
                f"| {corp} | {split} | {ctrl_name} | {statistics.median(cw):.2f} | {statistics.median(cc):.2f} | "
                f"{statistics.median(cm):.2f} | 0.00 | {statistics.median(cl):.2f} | ref | ref | ref |"
            )
        for arm in arms:
            w_vals, c_vals, m_vals, rec_vals, lf_vals = [], [], [], [], []
            r_avx_w, r_sca_w, r_avx_c = [], [], []
            wins_avx = 0
            wins_sca = 0
            for rnd in rounds:
                d = by_key[(corp, split, rnd)]
                if arm not in d:
                    continue
                row = d[arm]
                avx = d["C_prod_avx2"]
                sca = d["C_prod_scalar"]
                w = float(row["wall_ms"])
                c = float(row["proc_cpu_ms"])
                w_vals.append(w)
                c_vals.append(c)
                m_vals.append(float(row["mtf_ms"]))
                rec_vals.append(float(row["reconcile_ms"]))
                lf_vals.append(float(row["lf_ms"]))
                aw = float(avx["wall_ms"])
                sw = float(sca["wall_ms"])
                ac = float(avx["proc_cpu_ms"])
                r_avx_w.append(w / aw if aw > 0 else math.nan)
                r_sca_w.append(w / sw if sw > 0 else math.nan)
                r_avx_c.append(c / ac if ac > 0 else math.nan)
                if w < aw:
                    wins_avx += 1
                if w < sw:
                    wins_sca += 1
            if not w_vals:
                continue
            ma, loa, hia = bootstrap_median_ci(r_avx_w)
            ms, los, his = bootstrap_median_ci(r_sca_w)
            mc, loc, hic = bootstrap_median_ci(r_avx_c)
            n = len(w_vals)
            print(
                f"| {corp} | {split} | {arm} | {statistics.median(w_vals):.2f} | {statistics.median(c_vals):.2f} | "
                f"{statistics.median(m_vals):.2f} | {statistics.median(rec_vals):.3f} | {statistics.median(lf_vals):.2f} | "
                f"{ma:.3f}x [{loa:.3f},{hia:.3f}] ({wins_avx}/{n}) | "
                f"{ms:.3f}x [{los:.3f},{his:.3f}] ({wins_sca}/{n}) | "
                f"{mc:.3f}x [{loc:.3f},{hic:.3f}] |"
            )


def analyze_m2(path: Path):
    rows = list(csv.DictReader(path.open(), delimiter="\t"))
    by_key = defaultdict(dict)
    for r in rows:
        by_key[(r["corpus"], r["split"], r["mode"], int(r["round"]))][r["arm"]] = r

    groups = sorted({(r["corpus"], r["split"], r["mode"]) for r in rows})
    arms = ["C_serial_avx2", "C_whole2t_avx2", "C_whole2t_scalar", "M2_early_p8k", "M2_early_p16k"]
    print("\n## M2 Summary (Progressive Early-Packet Pipe vs Whole-Block 2T & Serial)")
    print(
        "| Corpus | Mode | Arm | Wall ms | Tot CPU ms | Post-EOB ms | Rec ms | Handover KiB | Peak KiB | vs Whole2T AVX2 wall [95% CI] | vs Serial AVX2 wall |"
    )
    print("|---|---|---|---:|---:|---:|---:|---:|---:|---|---|")
    for corp, split, mode in groups:
        rounds = sorted(rnd for (c, s, m, rnd) in by_key if c == corp and s == split and m == mode)
        for arm in arms:
            w_vals, tc_vals, pe_vals, rec_vals, ho_vals, pk_vals = [], [], [], [], [], []
            r_w2t, r_ser = [], []
            wins_w2t = 0
            for rnd in rounds:
                d = by_key[(corp, split, mode, rnd)]
                if arm not in d:
                    continue
                row = d[arm]
                w = float(row["wall_ms"])
                w_vals.append(w)
                tc_vals.append(float(row["tot_cpu_ms"]))
                pe_vals.append(float(row["post_eob_ms"]))
                rec_vals.append(float(row["reconcile_ms"]))
                ho_vals.append(float(row["handover_kb"]))
                pk_vals.append(float(row["peak_inflight_kb"]))
                cw = float(d["C_whole2t_avx2"]["wall_ms"])
                sw = float(d["C_serial_avx2"]["wall_ms"])
                r_w2t.append(w / cw if cw > 0 else math.nan)
                r_ser.append(w / sw if sw > 0 else math.nan)
                if w < cw:
                    wins_w2t += 1
            if not w_vals:
                continue
            mw, low, hiw = bootstrap_median_ci(r_w2t)
            ms, los, his = bootstrap_median_ci(r_ser)
            n = len(w_vals)
            print(
                f"| {corp} | {mode} | {arm} | {statistics.median(w_vals):.2f} | {statistics.median(tc_vals):.2f} | "
                f"{statistics.median(pe_vals):.2f} | {statistics.median(rec_vals):.3f} | "
                f"{statistics.median(ho_vals):.1f} | {statistics.median(pk_vals):.1f} | "
                f"{mw:.3f}x [{low:.3f},{hiw:.3f}] ({wins_w2t}/{n}) | {ms:.3f}x [{los:.3f},{his:.3f}] |"
            )


def analyze_m3(path: Path):
    rows = list(csv.DictReader(path.open(), delimiter="\t"))
    by_key = defaultdict(dict)
    for r in rows:
        if r["arm"] == "NO_ELIGIBLE_RUNS":
            continue
        by_key[(r["corpus"], r["split"], int(r["thresh"]), int(r["round"]))][r["arm"]] = r

    groups = sorted({(r["corpus"], r["split"], int(r["thresh"])) for r in rows if r["arm"] != "NO_ELIGIBLE_RUNS"})
    print("\n## M3 Summary (Multi-Core Bounded Speculative Same-Table Selector-Run Interiors)")
    print(
        "| Corpus | Thresh | Arm | Runs | Synced % | Adopted syms | Wasted syms | Mean sync bits | Wall ms | CPU ms | Wall vs 1T [95% CI] | CPU vs 1T |"
    )
    print("|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---|---|")
    for corp, split, th in groups:
        rounds = sorted(rnd for (c, s, t, rnd) in by_key if c == corp and s == split and t == th)
        for arm in ("C_auth_1t", "M3_spec_2t_huff", "M3_spec_2t_huff_mtf"):
            w_vals, c_vals, r_w, r_c = [], [], [], []
            wins = 0
            sample = None
            for rnd in rounds:
                d = by_key[(corp, split, th, rnd)]
                if arm not in d:
                    continue
                row = d[arm]
                sample = row
                w = float(row["wall_ms"])
                c = float(row["proc_cpu_ms"])
                cw = float(d["C_auth_1t"]["wall_ms"])
                cc = float(d["C_auth_1t"]["proc_cpu_ms"])
                w_vals.append(w)
                c_vals.append(c)
                r_w.append(w / cw if cw > 0 else math.nan)
                r_c.append(c / cc if cc > 0 else math.nan)
                if w < cw:
                    wins += 1
            if not w_vals or sample is None:
                continue
            mw, low, hiw = bootstrap_median_ci(r_w)
            mc, loc, hic = bootstrap_median_ci(r_c)
            er = int(sample["elig_runs"])
            sr = int(sample["synced_runs"])
            spct = (100.0 * sr / er) if er > 0 else 0.0
            n = len(w_vals)
            print(
                f"| {corp} | >={th} | {arm} | {er} | {spct:.1f}% | {sample['adopted_syms']} | {sample['wasted_syms']} | "
                f"{float(sample['mean_sync_bits']):.1f} | {statistics.median(w_vals):.2f} | {statistics.median(c_vals):.2f} | "
                f"{mw:.3f}x [{low:.3f},{hiw:.3f}] ({wins}/{n}) | {mc:.3f}x [{loc:.3f},{hic:.3f}] |"
            )


def main():
    if len(sys.argv) < 3:
        print("usage: analyze.py <m1|m2|m3> <tsv_path>")
        sys.exit(2)
    mode = sys.argv[1]
    p = Path(sys.argv[2])
    if mode == "m1":
        analyze_m1(p)
    elif mode == "m2":
        analyze_m2(p)
    elif mode == "m3":
        analyze_m3(p)
    else:
        raise SystemExit(f"unknown mode {mode}")


if __name__ == "__main__":
    main()
