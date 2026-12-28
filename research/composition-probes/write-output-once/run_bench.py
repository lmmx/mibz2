#!/usr/bin/env python3
"""Interleaved paired benchmark runner and analyzer for decoder-composition--write-output-once.

Runs each measurement in a fresh process so every decode allocates fresh anonymous memory
and measures api_ms, drop_ms (munmap), total_ms, api_cpu_s (user+sys), page faults,
AnonHugePages, and VmHWM separately.
"""

import argparse
import json
import math
import os
import pathlib
import random
import statistics
import subprocess
import sys


def run_one(bin_path: str, corpus: str, workers: int, arm: str, frag_mb: int, prep_threads: int) -> dict:
    env = os.environ.copy()
    if arm == "HNA":
        env["WOO_PREP_THREADS"] = str(prep_threads)
    res = subprocess.run(
        [bin_path, "bench", corpus, str(workers), arm, str(frag_mb)],
        capture_output=True,
        text=True,
        check=True,
        env=env,
    )
    line = res.stdout.strip().splitlines()[-1]
    rec = json.loads(line)
    rec["prep_threads"] = prep_threads if arm == "HNA" else 0
    return rec


def paired_ratio_ci(cand: list[float], ctrl: list[float], n_boot: int = 2000, seed: int = 42) -> tuple[float, float, float, int]:
    assert len(cand) == len(ctrl) and len(cand) > 0
    ratios = [a / b for a, b in zip(cand, ctrl)]
    med = statistics.median(ratios)
    wins = sum(1 for a, b in zip(cand, ctrl) if a < b)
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


def summarise(records: list[dict], arms: list[str], ctrl_arm: str = "Q") -> None:
    by_arm = {a: [] for a in arms}
    for r in records:
        by_arm[r["arm"]].append(r)

    ctrl = by_arm[ctrl_arm]
    print(f"\n=== Summary (n={len(ctrl)} paired rounds, control={ctrl_arm}) ===")
    hdr = (
        f"{'Arm':<5} {'API ms':>8} {'API ratio [95% CI]':>24} {'W':>4} "
        f"{'Drop ms':>8} {'Tot ms':>8} {'CPU s':>7} {'CPU ratio [95% CI]':>24} "
        f"{'User s':>7} {'Sys s':>7} {'MinFlt':>8} {'HugeMiB':>8} {'HWM MiB':>8}"
    )
    print(hdr)
    print("-" * len(hdr))
    for a in arms:
        rs = by_arm[a]
        api_med = statistics.median(r["api_ms"] for r in rs)
        drop_med = statistics.median(r["drop_ms"] for r in rs)
        tot_med = statistics.median(r["total_ms"] for r in rs)
        cpu_med = statistics.median(r["api_cpu_s"] for r in rs)
        usr_med = statistics.median(r["api_user_s"] for r in rs)
        sys_med = statistics.median(r["api_sys_s"] for r in rs)
        flt_med = int(statistics.median(r["api_minflt"] for r in rs))
        huge_med = statistics.median(r["anon_huge_kib"] for r in rs) / 1024.0
        hwm_med = statistics.median(r["vm_hwm_kib"] for r in rs) / 1024.0
        if a == ctrl_arm:
            api_str = "1.0000 (control)"
            cpu_str = "1.0000 (control)"
            w_str = "-"
        else:
            am, alo, ahi, aw = paired_ratio_ci([r["api_ms"] for r in rs], [r["api_ms"] for r in ctrl])
            cm, clo, chi, _ = paired_ratio_ci([r["api_cpu_s"] for r in rs], [r["api_cpu_s"] for r in ctrl])
            api_str = f"{am:.4f} [{alo:.4f},{ahi:.4f}]"
            cpu_str = f"{cm:.4f} [{clo:.4f},{chi:.4f}]"
            w_str = f"{aw}/{len(ctrl)}"
        print(
            f"{a:<5} {api_med:8.2f} {api_str:>24} {w_str:>4} "
            f"{drop_med:8.2f} {tot_med:8.2f} {cpu_med:7.4f} {cpu_str:>24} "
            f"{usr_med:7.4f} {sys_med:7.4f} {flt_med:8d} {huge_med:8.1f} {hwm_med:8.1f}"
        )


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin-dir", required=True, help="Directory containing woo_bench_<ARM> binaries")
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--arms", default="Q,H,N,HN,HNA")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--prep-threads", type=int, default=1)
    ap.add_argument("--rounds", type=int, default=7)
    ap.add_argument("--frag-mb", type=int, default=0)
    ap.add_argument("--out", required=True, help="Output JSONL path")
    args = ap.parse_args()

    arms = [a.strip() for a in args.arms.split(",") if a.strip()]
    out_p = pathlib.Path(args.out)
    out_p.parent.mkdir(parents=True, exist_ok=True)

    # 1 discarded warmup per arm
    for a in arms:
        b = str(pathlib.Path(args.bin_dir) / f"woo_bench_{a}")
        _ = run_one(b, args.corpus, args.workers, a, args.frag_mb, args.prep_threads)

    records = []
    with out_p.open("w") as f:
        for rnd in range(args.rounds):
            # Rotated and alternating reversed order for drift balance
            order = arms[rnd % len(arms):] + arms[:rnd % len(arms)]
            if rnd % 2 == 1:
                order = list(reversed(order))
            for a in order:
                b = str(pathlib.Path(args.bin_dir) / f"woo_bench_{a}")
                rec = run_one(b, args.corpus, args.workers, a, args.frag_mb, args.prep_threads)
                rec["round"] = rnd
                records.append(rec)
                f.write(json.dumps(rec) + "\n")
                f.flush()
    summarise(records, arms)


if __name__ == "__main__":
    main()
