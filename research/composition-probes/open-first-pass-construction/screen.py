#!/usr/bin/env python3
"""Build, exactness-verify, and run Stage 1 metered & uninstrumented paired screens."""

import argparse
import math
import random
import statistics
import subprocess
import sys
from pathlib import Path

PROBE = Path(__file__).resolve().parent
sys.path.insert(0, str(PROBE))
import stage


def run_meter_screen(arms, wiki, raw, mode="pool_vec", workers=2, iters=3, reuse=False):
    """Build, exactness-verify, and run metered Stage 1 attribution across arms."""
    exes = {}
    for arm in arms:
        print(f"=== BUILDING {arm} (meter, fast, reuse={reuse}) ===", flush=True)
        exes[arm] = stage.stage_arm(arm, meter=True, fast=True, reuse=reuse)
        out = subprocess.check_output([str(exes[arm]), "verify", str(wiki), str(raw)], text=True)
        v = [l for l in out.splitlines() if l.startswith("VERIFY_OK")][0]
        eh = [l for l in out.splitlines() if "edges_hash_xor" in l][0]
        print(f"  {arm}: {v} | {eh}", flush=True)

    print(f"\n=== METERED SCREEN ({mode} {workers}W x1, 1 warmup + {iters} iters) ===", flush=True)
    for arm in arms:
        out = subprocess.check_output(
            [str(exes[arm]), "bench", mode, str(wiki), str(workers), "1", str(iters)],
            text=True,
        )
        it_lines = [l for l in out.splitlines() if l.startswith("ITER")]
        walls = sorted(int(l.split("\t")[4]) / 1e6 for l in it_lines)
        hwms = [int(l.split("\t")[10]) for l in it_lines]
        m = {}
        for l in out.splitlines():
            if l.startswith("METER"):
                p = l.split("\t")
                m[p[1]] = p[2]

        def ms(k):
            return int(m.get(k, 0)) / (iters * 1e6)

        grown = int(m.get("resize_grown_bytes", 0)) // iters // 1048576
        chks = int(m.get("total_chunks", 0)) // iters
        eh = m.get("edges_hash_xor", "?")
        print(
            f"{arm:14s} | wall={walls[len(walls) // 2]:6.1f}ms | "
            f"res={ms('out_resize_ns'):5.1f} p1={ms('pass1_ns'):5.1f} "
            f"ind={ms('induced_ns'):5.1f} wire={ms('wire_ns'):4.1f} "
            f"ch={ms('tour_chase_ns'):5.1f} sp={ms('tour_spell_ns'):5.1f} "
            f"rle={ms('rle_crc_ns'):4.1f} | grown={grown:3d}MB chks={chks:5d} "
            f"hwm={max(hwms):6d}KiB hash={eh}",
            flush=True,
        )


def paired_t_ci(ratios):
    """Geometric mean and descriptive 95% paired t-interval on log ratios."""
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mean = sum(logs) / n
    if n < 2:
        return math.exp(mean), math.exp(mean), math.exp(mean)
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    # 95% t critical values (two-sided) for df = n-1
    t_table = {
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
    }
    tcrit = t_table.get(n - 1, 2.045)
    return math.exp(mean), math.exp(mean - tcrit * se), math.exp(mean + tcrit * se)


def run_paired(
    base_arm,
    cand_arms,
    bz_path,
    wiki,
    raw,
    mode="pool_reader",
    workers=2,
    rounds=9,
    jcc=False,
    fast=False,
    seed=42,
    reuse=False,
    warmup=1,
):
    """Run randomized paired uninstrumented benchmarks with 95% paired t-CI."""
    arms = [base_arm] + list(cand_arms)
    exes = {}
    for arm in arms:
        print(
            f"=== BUILDING {arm} (uninstrumented, jcc={jcc}, fast={fast}, reuse={reuse}) ===",
            flush=True,
        )
        exes[arm] = stage.stage_arm(arm, meter=False, jcc=jcc, fast=fast, reuse=reuse)
        out = subprocess.check_output([str(exes[arm]), "verify", str(wiki), str(raw)], text=True)
        v = [l for l in out.splitlines() if l.startswith("VERIFY_OK")][0]
        print(f"  {arm}: {v}", flush=True)

    rng = random.Random(seed)
    data = {arm: [] for arm in arms}
    cpu_data = {arm: [] for arm in arms}
    hwm_data = {arm: [] for arm in arms}
    mf_data = {arm: [] for arm in arms}
    expected_bytes = None
    expected_fold = None

    for r in range(rounds):
        order = list(arms)
        rng.shuffle(order)
        for arm in order:
            out = subprocess.check_output(
                [str(exes[arm]), "bench", mode, str(bz_path), str(workers), str(warmup), "1"],
                text=True,
            )
            line = [l for l in out.splitlines() if l.startswith("ITER")][0]
            p = line.split("\t")
            wall_ms = int(p[4]) / 1e6
            nbytes = int(p[5])
            fold = int(p[6])
            mf = int(p[7])
            cpu_ticks = int(p[8]) + int(p[9])
            hwm = int(p[10])
            if expected_bytes is None:
                expected_bytes, expected_fold = nbytes, fold
            else:
                assert (nbytes, fold) == (expected_bytes, expected_fold), (
                    f"MISMATCH on {arm}: {(nbytes, fold)} != {(expected_bytes, expected_fold)}"
                )
            data[arm].append(wall_ms)
            cpu_data[arm].append(max(cpu_ticks, 1))
            hwm_data[arm].append(hwm)
            mf_data[arm].append(mf)
            print(f"RAW\t{r}\t{arm}\t{wall_ms:.3f}\t{cpu_ticks}\t{mf}\t{hwm}", flush=True)

    print(
        f"\n=== PAIRED RESULT ({mode} {workers}W, {bz_path.name}, rounds={rounds}, warmup={warmup}, jcc={jcc}, fast={fast}) ===",
        flush=True,
    )
    print(f"Verified bytes={expected_bytes} fold={expected_fold}", flush=True)
    b_med = statistics.median(data[base_arm])
    b_hwm = statistics.median(hwm_data[base_arm])
    b_mf = statistics.median(mf_data[base_arm])
    print(
        f"{base_arm:16s} | med_wall={b_med:7.2f} ms | med_cpu_ticks={statistics.median(cpu_data[base_arm]):5.1f} | "
        f"med_mf={b_mf:7.0f} | med_hwm={b_hwm:7.0f} KiB | BASE",
        flush=True,
    )
    for arm in cand_arms:
        ratios = [c / b for c, b in zip(data[arm], data[base_arm])]
        gm, lo, hi = paired_t_ci(ratios)
        wins = sum(1 for c, b in zip(data[arm], data[base_arm]) if c < b)
        c_ratios = [c / b for c, b in zip(cpu_data[arm], cpu_data[base_arm])]
        cgm, clo, chi = paired_t_ci(c_ratios)
        med = statistics.median(data[arm])
        hwm = statistics.median(hwm_data[arm])
        mf = statistics.median(mf_data[arm])
        print(
            f"{arm:16s} | med_wall={med:7.2f} ms | wall={gm:.4f} [{lo:.4f}, {hi:.4f}] ({wins}/{rounds}) | "
            f"cpu={cgm:.4f} [{clo:.4f}, {chi:.4f}] | mf={mf:7.0f} | hwm={hwm:7.0f} KiB ({hwm / b_hwm:.4f}x)",
            flush=True,
        )


def main():
    """Parse CLI arguments and run either metered or paired screening."""
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    m = sub.add_parser("meter")
    m.add_argument("--wiki", required=True)
    m.add_argument("--raw", required=True)
    m.add_argument("--mode", default="pool_vec")
    m.add_argument("--workers", type=int, default=2)
    m.add_argument("--iters", type=int, default=3)
    m.add_argument("--reuse", action="store_true")
    m.add_argument("arms", nargs="+")

    p = sub.add_parser("paired")
    p.add_argument("--bz", required=True)
    p.add_argument("--wiki", required=True)
    p.add_argument("--raw", required=True)
    p.add_argument("--mode", default="pool_reader")
    p.add_argument("--workers", type=int, default=2)
    p.add_argument("--rounds", type=int, default=9)
    p.add_argument("--warmup", type=int, default=1)
    p.add_argument("--jcc", action="store_true")
    p.add_argument("--fast", action="store_true")
    p.add_argument("--reuse", action="store_true")
    p.add_argument("--seed", type=int, default=42)
    p.add_argument("base")
    p.add_argument("cands", nargs="+")

    args = ap.parse_args()
    if args.cmd == "meter":
        run_meter_screen(
            args.arms,
            Path(args.wiki),
            Path(args.raw),
            args.mode,
            args.workers,
            args.iters,
            args.reuse,
        )
    else:
        run_paired(
            args.base,
            args.cands,
            Path(args.bz),
            Path(args.wiki),
            Path(args.raw),
            args.mode,
            args.workers,
            args.rounds,
            args.jcc,
            args.fast,
            args.seed,
            args.reuse,
            args.warmup,
        )


if __name__ == "__main__":
    main()
