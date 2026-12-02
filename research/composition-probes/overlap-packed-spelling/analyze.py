#!/usr/bin/env python3
"""Pure-stdlib statistical analyzer for overlap-packed-spelling Stage 1–3 data."""

import csv
import math
import random
import statistics
import sys
from collections import defaultdict
from pathlib import Path


def quantile(xs: list[float], q: float) -> float:
    s = sorted(xs)
    if not s:
        return 0.0
    pos = (len(s) - 1) * q
    lo = int(math.floor(pos))
    hi = min(lo + 1, len(s) - 1)
    frac = pos - lo
    return s[lo] * (1.0 - frac) + s[hi] * frac


def paired_ratio_ci(cand: list[float], ctrl: list[float], n_boot: int = 4000, seed: int = 42) -> tuple[float, float, float, int]:
    ratios = [c / b for c, b in zip(cand, ctrl) if b > 0]
    med = statistics.median(ratios)
    wins = sum(1 for r in ratios if r < 1.0)
    rng = random.Random(seed)
    n = len(ratios)
    boots = []
    for _ in range(n_boot):
        sample = [ratios[rng.randrange(n)] for _ in range(n)]
        boots.append(statistics.median(sample))
    boots.sort()
    lo = boots[int(0.025 * n_boot)]
    hi = boots[int(0.975 * n_boot)]
    return med, lo, hi, wins


def summarize_census(path: Path) -> None:
    by_regime: dict[str, list[dict]] = defaultdict(list)
    with path.open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            by_regime[row["regime"]].append(row)

    print(f"=== CENSUS SUMMARY: {path.name} ===")
    hdr = (
        "regime\tblks\tm_M\twords/b\tlong/b\tlong_vis%\ttop64%\ttop256%\t"
        "desc_KiB/b\tc0_KiB/b\tdag_KiB/b\tdag_ratio\tdag_wr_ratio\t"
        "sub_KiB/b\tsub_ratio\tp2_KiB/b\tp2_ratio\tp2_med_tot_KiB\t"
        "p3_KiB/b\tp3_hot_KiB/b\tp4_desc_KiB/b\tp4_sp_KiB/b\tp4_tot_ratio"
    )
    print(hdr)
    for reg in ["open1_16", "open2_16_8", "open2_16_4"]:
        rows = by_regime.get(reg, [])
        if not rows:
            continue
        nb = len(rows)
        tot_m = sum(int(r["m"]) for r in rows) / 1e6
        avg_words = sum(int(r["words"]) for r in rows) / nb
        avg_long = sum(int(r["long_words"]) for r in rows) / nb
        avg_lvis = sum(float(r["long_vis_pct"]) for r in rows) / nb
        avg_t64 = sum(float(r["top64_pct"]) for r in rows) / nb
        avg_t256 = sum(float(r["top256_pct"]) for r in rows) / nb
        desc_b = sum(int(r["desc_B"]) for r in rows)
        c0_b = sum(int(r["c0_spell_B"]) for r in rows)
        dag_b = sum(int(r["dag_spell_B"]) for r in rows)
        dag_wr = sum(int(r["dag_writes_B"]) for r in rows)
        c0_wr = sum(int(r["c0_writes_B"]) for r in rows)
        sub_b = sum(int(r["substr_spell_B"]) for r in rows)
        p2_b = sum(int(r["p2_super_B"]) for r in rows)
        p3_b = sum(int(r["p3_hot85_B"]) for r in rows)
        p3_hp = sum(int(r["p3_hot_prefix_B"]) for r in rows)
        p4_d = sum(int(r["p4_uni_desc_B"]) for r in rows)
        p4_s = sum(int(r["p4_uni_spell_B"]) for r in rows)

        p2_tots = [(int(r["desc_B"]) + int(r["p2_super_B"])) / 1024.0 for r in rows]
        c0_tots = [(int(r["desc_B"]) + int(r["c0_spell_B"])) / 1024.0 for r in rows]
        p2_med_tot = statistics.median(p2_tots)
        c0_med_tot = statistics.median(c0_tots)
        p2_lt256 = sum(1 for x in p2_tots if x < 256.0)
        c0_lt256 = sum(1 for x in c0_tots if x < 256.0)

        print(
            f"{reg}\t{nb}\t{tot_m:.3f}\t{avg_words:.1f}\t{avg_long:.1f}\t{avg_lvis:.2f}\t"
            f"{avg_t64:.2f}\t{avg_t256:.2f}\t{desc_b/nb/1024:.2f}\t{c0_b/nb/1024:.2f}\t"
            f"{dag_b/nb/1024:.2f}\t{dag_b/max(1,c0_b):.4f}\t{dag_wr/max(1,c0_wr):.4f}\t"
            f"{sub_b/nb/1024:.2f}\t{sub_b/max(1,c0_b):.4f}\t{p2_b/nb/1024:.2f}\t{p2_b/max(1,c0_b):.4f}\t"
            f"{p2_med_tot:.1f} (c0={c0_med_tot:.1f}; <256K: {p2_lt256}/{nb} vs {c0_lt256}/{nb})\t"
            f"{p3_b/nb/1024:.2f}\t{p3_hp/nb/1024:.2f}\t{p4_d/nb/1024:.2f}\t{p4_s/nb/1024:.2f}\t"
            f"{(p4_d+p4_s)/max(1,desc_b+c0_b):.4f}"
        )


def summarize_oracle(path: Path, ctrl_arm: str) -> None:
    by_arm: dict[str, list[dict]] = defaultdict(list)
    with path.open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            if not row.get("arm") or not row.get("cpu_ms"):
                continue
            by_arm[row["arm"]].append(row)

    print(f"=== ORACLE SUMMARY: {path.name} (ctrl={ctrl_arm}) ===")
    ctrl_cpu = [float(r["cpu_ms"]) for r in by_arm[ctrl_arm]]
    for arm, rows in by_arm.items():
        cpus = [float(r["cpu_ms"]) for r in rows]
        walls = [float(r["wall_ms"]) for r in rows]
        med_c = statistics.median(cpus)
        iqr_c = quantile(cpus, 0.75) - quantile(cpus, 0.25)
        spread = iqr_c / med_c if med_c > 0 else 0.0
        valid = "VALID" if spread <= 0.10 else "HIGH_SPREAD"
        rmed, rlo, rhi, wins = paired_ratio_ci(cpus, ctrl_cpu)
        sp_kib = int(rows[0]["spell_B"]) / 1024.0
        desc_kib = int(rows[0]["desc_B"]) / 1024.0
        print(
            f"{arm:20s} cpu_med={med_c:7.2f}ms wall_med={statistics.median(walls):7.2f}ms "
            f"IQR/med={spread:.4f} [{valid:11s}] vs_{ctrl_arm}={rmed:.4f} [{rlo:.4f},{rhi:.4f}] "
            f"wins={wins}/{len(cpus)} spell={sp_kib:8.1f}KiB desc={desc_kib:7.1f}KiB"
        )


def summarize_paid(path: Path, ctrl_arm: str = "o1_c0") -> None:
    by_arm: dict[str, list[dict]] = defaultdict(list)
    with path.open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            by_arm[row["arm"]].append(row)
    print(f"=== PAID SUMMARY: {path.name} (ctrl={ctrl_arm}) ===")
    ctrl_tot = [float(r["total_cpu_ms"]) for r in by_arm[ctrl_arm]]
    ctrl_bld = [float(r["build_cpu_ms"]) for r in by_arm[ctrl_arm]]
    ctrl_wlk = [float(r["walk_cpu_ms"]) for r in by_arm[ctrl_arm]]
    for arm, rows in by_arm.items():
        tots = [float(r["total_cpu_ms"]) for r in rows]
        blds = [float(r["build_cpu_ms"]) for r in rows]
        wlks = [float(r["walk_cpu_ms"]) for r in rows]
        med_t = statistics.median(tots)
        iqr_t = quantile(tots, 0.75) - quantile(tots, 0.25)
        spread = iqr_t / med_t if med_t > 0 else 0.0
        rmed, rlo, rhi, wins = paired_ratio_ci(tots, ctrl_tot)
        bmed, _, _, _ = paired_ratio_ci(blds, ctrl_bld)
        wmed, _, _, _ = paired_ratio_ci(wlks, ctrl_wlk)
        print(
            f"{arm:12s} tot={med_t:7.2f}ms (vs_ctrl={rmed:.4f} [{rlo:.4f},{rhi:.4f}] {wins}/{len(tots)}) "
            f"bld={statistics.median(blds):6.2f}ms ({bmed:.4f}x) wlk={statistics.median(wlks):6.2f}ms ({wmed:.4f}x) "
            f"IQR/med={spread:.4f} spell={int(rows[0]['spell_B'])/1024:.1f}KiB "
            f"writes={int(rows[0]['writes_B'])/1024:.1f}KiB scratch={int(rows[0]['peak_scratch_B'])/1024:.1f}KiB "
            f"dag_hits={rows[0]['dag_hits']}"
        )


if __name__ == "__main__":
    mode = sys.argv[1]
    if mode == "census":
        summarize_census(Path(sys.argv[2]))
    elif mode == "oracle":
        summarize_oracle(Path(sys.argv[2]), sys.argv[3])
    elif mode == "paid":
        summarize_paid(Path(sys.argv[2]), sys.argv[3] if len(sys.argv) > 3 else "o1_c0")
    else:
        sys.exit(f"unknown mode {mode}")
