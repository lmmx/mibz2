#!/usr/bin/env python3
"""Randomized paired fresh-process benchmark runner for `worker-survival-safe-stack`.

Charges complete process execution (allocation, first-touch, decoding, verification,
and full LE64 byte consumption) via fresh processes per arm per round, recording:
- wall API ms and wall full-consumed ms
- exact child user+sys CPU ms via `os.wait4` (`ru_utime + ru_stime`)
- minor/major page faults (`minflt`/`majflt`)
- peak RSS (`VmHWM` KiB)
- exact output byte length and LE64 fold verification across all arms.
"""
from __future__ import annotations

import argparse
import math
import os
import random
import statistics
import subprocess
import sys
import tempfile
import time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BINS = ROOT / "target" / "worker-survival" / "bins"
RESULTS = HERE / "results"

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
    15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}


def bin_for(variant: str, arm: str, placed: bool) -> Path:
    suffix = "placed" if placed else "plain"
    p = BINS / f"driver-{variant}-{arm}-{suffix}"
    if not p.exists():
        raise FileNotFoundError(f"missing binary {p}; run stage.py first")
    return p


def run_child(cmd: list[str], env: dict[str, str]) -> tuple[str, float, float]:
    """Run cmd in a fresh child process; return (stdout, user_ms, sys_ms) via os.wait4."""
    # Reading pipes after wait4 can block forever if either writer fills
    # its pipe. A large diagnostic must not turn a mismatch into a hang.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        proc = subprocess.Popen(cmd, stdout=out, stderr=err, env=env)
        _, status, rusage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        if proc.returncode:
            err.seek(0)
            diagnostic = err.read(4096).decode("utf-8", errors="replace")
            context = out.read(4096).decode("utf-8", errors="replace")
            raise RuntimeError(
                f"cmd failed ({proc.returncode}): {cmd}\nstderr:\n{diagnostic}\nstdout:\n{context}"
            )
        return out.read().decode("utf-8").strip(), rusage.ru_utime * 1e3, rusage.ru_stime * 1e3


def geomean_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(x) for x in ratios]
    m = statistics.mean(logs)
    n = len(logs)
    if n < 2:
        g = math.exp(m)
        return g, g, g
    sd = statistics.stdev(logs)
    t = T95.get(n - 1, 1.96)
    half = t * sd / math.sqrt(n)
    return math.exp(m), math.exp(m - half), math.exp(m + half)


def run_verify(variant: str, arms: list[str], placed: bool, corpora: list[Path], workers: int) -> None:
    env = dict(os.environ)
    env.pop("GLIBC_TUNABLES", None)
    for corpus in corpora:
        ref_sig = None
        for arm in arms:
            exe = bin_for(variant, arm, placed)
            out, _, _ = run_child([str(exe), "verify", str(corpus), str(workers)], env)
            parts = out.split("\t")
            assert parts[0] == "VERIFY_OK", f"unexpected verify output: {out}"
            sig = (parts[2], parts[3], parts[4])
            if ref_sig is None:
                ref_sig = sig
            else:
                assert sig == ref_sig, f"parity mismatch on {corpus.name} arm={arm}: {sig} vs {ref_sig}"
            print(f"  [verify {variant}] {corpus.name:16s} {arm:11s} {out}", flush=True)


def run_benchmark(
    variant: str,
    arms: list[str],
    placed: bool,
    route: str,
    corpus: Path,
    workers: int,
    rounds: int,
    seed: int,
    hugetlb: bool,
    out_tsv: Path,
) -> dict[str, dict[str, float]]:
    RESULTS.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    if hugetlb:
        env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
    else:
        env.pop("GLIBC_TUNABLES", None)

    rng = random.Random(seed)
    rows: list[dict[str, object]] = []
    by_round: dict[int, dict[str, dict[str, float]]] = defaultdict(dict)
    ref_len_fold = None

    with out_tsv.open("w", encoding="utf-8") as f:
        header = (
            "round\tvariant\tarm\troute\tcorpus\tworkers\thugetlb\twidth\t"
            "api_ms\tfull_ms\tuser_ms\tsys_ms\tcpu_ms\tminflt\tmajflt\trss_kib\tout_len\tfold"
        )
        f.write(header + "\n")
        for r in range(1, rounds + 1):
            order = list(arms)
            rng.shuffle(order)
            for arm in order:
                exe = bin_for(variant, arm, placed)
                out, user_ms, sys_ms = run_child(
                    [str(exe), "run", route, str(corpus), str(workers)],
                    env,
                )
                parts = out.split("\t")
                assert parts[0] == "RUN", f"bad RUN output: {out}"
                width = int(parts[2])
                api_ms = float(parts[3])
                full_ms = float(parts[4])
                minflt = int(parts[5])
                majflt = int(parts[6])
                rss_kib = int(parts[9])
                out_len = int(parts[10])
                fold = parts[11]
                cpu_ms = user_ms + sys_ms
                if ref_len_fold is None:
                    ref_len_fold = (out_len, fold)
                else:
                    assert (out_len, fold) == ref_len_fold, (
                        f"fold mismatch round={r} arm={arm}: {(out_len, fold)} vs {ref_len_fold}"
                    )
                line = (
                    f"{r}\t{variant}\t{arm}\t{route}\t{corpus.name}\t{workers}\t{int(hugetlb)}\t{width}\t"
                    f"{api_ms:.3f}\t{full_ms:.3f}\t{user_ms:.3f}\t{sys_ms:.3f}\t{cpu_ms:.3f}\t"
                    f"{minflt}\t{majflt}\t{rss_kib}\t{out_len}\t{fold}"
                )
                f.write(line + "\n")
                f.flush()
                rec = {
                    "api_ms": api_ms,
                    "full_ms": full_ms,
                    "user_ms": user_ms,
                    "sys_ms": sys_ms,
                    "cpu_ms": cpu_ms,
                    "minflt": float(minflt),
                    "rss_kib": float(rss_kib),
                    "width": float(width),
                }
                by_round[r][arm] = rec
                rows.append({"round": r, "arm": arm, **rec})

    # Summary vs first arm (stock)
    base_arm = arms[0]
    print(
        f"\n=== SUMMARY variant={variant} route={route} corpus={corpus.name} "
        f"workers={workers} hugetlb={int(hugetlb)} rounds={rounds} ===",
        flush=True,
    )
    summary: dict[str, dict[str, float]] = {}
    for arm in arms:
        api_vals = [by_round[r][arm]["api_ms"] for r in range(1, rounds + 1)]
        full_vals = [by_round[r][arm]["full_ms"] for r in range(1, rounds + 1)]
        cpu_vals = [by_round[r][arm]["cpu_ms"] for r in range(1, rounds + 1)]
        sys_vals = [by_round[r][arm]["sys_ms"] for r in range(1, rounds + 1)]
        flt_vals = [by_round[r][arm]["minflt"] for r in range(1, rounds + 1)]
        rss_vals = [by_round[r][arm]["rss_kib"] for r in range(1, rounds + 1)]

        med_api = statistics.median(api_vals)
        med_full = statistics.median(full_vals)
        med_cpu = statistics.median(cpu_vals)
        med_sys = statistics.median(sys_vals)
        med_flt = statistics.median(flt_vals)
        med_rss = statistics.median(rss_vals)

        if arm == base_arm:
            print(
                f"  {arm:11s}  api={med_api:8.2f}ms  full={med_full:8.2f}ms  "
                f"cpu={med_cpu:8.2f}ms (sys={med_sys:6.1f}ms)  minflt={med_flt:8.0f}  rss={med_rss/1024:6.1f}MiB  [BASE]",
                flush=True,
            )
            summary[arm] = {
                "med_api": med_api,
                "med_full": med_full,
                "med_cpu": med_cpu,
                "med_rss": med_rss,
                "cpu_gm": 1.0,
                "full_gm": 1.0,
            }
        else:
            api_r = [by_round[r][arm]["api_ms"] / by_round[r][base_arm]["api_ms"] for r in range(1, rounds + 1)]
            full_r = [by_round[r][arm]["full_ms"] / by_round[r][base_arm]["full_ms"] for r in range(1, rounds + 1)]
            cpu_r = [by_round[r][arm]["cpu_ms"] / by_round[r][base_arm]["cpu_ms"] for r in range(1, rounds + 1)]
            rss_r = [by_round[r][arm]["rss_kib"] / by_round[r][base_arm]["rss_kib"] for r in range(1, rounds + 1)]

            ag, alo, ahi = geomean_ci(api_r)
            fg, flo, fhi = geomean_ci(full_r)
            cg, clo, chi = geomean_ci(cpu_r)
            rg, _, _ = geomean_ci(rss_r)
            cwins = sum(1 for x in cpu_r if x < 1.0)
            fwins = sum(1 for x in full_r if x < 1.0)
            print(
                f"  {arm:11s}  api={med_api:8.2f}ms ({ag:.4f} [{alo:.4f},{ahi:.4f}])  "
                f"full={med_full:8.2f}ms ({fg:.4f} [{flo:.4f},{fhi:.4f}] {fwins}/{rounds})  "
                f"cpu={med_cpu:8.2f}ms ({cg:.4f} [{clo:.4f},{chi:.4f}] {cwins}/{rounds})  "
                f"minflt={med_flt:8.0f}  rss={med_rss/1024:6.1f}MiB ({rg:.4f}x)",
                flush=True,
            )
            summary[arm] = {
                "med_api": med_api,
                "med_full": med_full,
                "med_cpu": med_cpu,
                "med_rss": med_rss,
                "api_gm": ag,
                "full_gm": fg,
                "full_lo": flo,
                "full_hi": fhi,
                "cpu_gm": cg,
                "cpu_lo": clo,
                "cpu_hi": chi,
                "rss_gm": rg,
                "cpu_wins": cwins,
                "full_wins": fwins,
            }
    return summary


def main() -> None:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_ver = sub.add_parser("verify")
    p_ver.add_argument("--variant", default="default")
    p_ver.add_argument("--arms", nargs="+", required=True)
    p_ver.add_argument("--placed", action="store_true")
    p_ver.add_argument("--workers", type=int, default=2)
    p_ver.add_argument("--corpora", nargs="+", required=True)

    p_run = sub.add_parser("run")
    p_run.add_argument("--variant", default="default")
    p_run.add_argument("--arms", nargs="+", required=True)
    p_run.add_argument("--placed", action="store_true")
    p_run.add_argument("--route", required=True)
    p_run.add_argument("--corpus", required=True)
    p_run.add_argument("--workers", type=int, default=2)
    p_run.add_argument("--rounds", type=int, default=8)
    p_run.add_argument("--seed", type=int, default=20261215)
    p_run.add_argument("--hugetlb", action="store_true")
    p_run.add_argument("--out", required=True)

    args = ap.parse_args()
    if args.cmd == "verify":
        run_verify(args.variant, args.arms, args.placed, [Path(c) for c in args.corpora], args.workers)
    else:
        run_benchmark(
            args.variant,
            args.arms,
            args.placed,
            args.route,
            Path(args.corpus),
            args.workers,
            args.rounds,
            args.seed,
            args.hugetlb,
            Path(args.out),
        )


if __name__ == "__main__":
    main()
