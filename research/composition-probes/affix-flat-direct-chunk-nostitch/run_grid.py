"""Deterministic balanced-round runner for `affix-flat-direct-chunk-nostitch`."""

import argparse
import os
import random
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "affix-nostitch" / "bin"
BZ2 = ROOT / "target" / "affix-nostitch" / "wikidata.bz2"
RAW = ROOT / "target" / "affix-nostitch" / "wikidata.raw"
RESULTS = HERE / "results"

EXPECTED_FOLD_X4 = 2207528678264994632
EXPECTED_BYTES_X4 = 838800784
EXPECTED_BLOCKS_X4 = 1724


def run_one(
    arm: str,
    route: str,
    copies: int = 4,
    warmup: int = 1,
    verify: bool = False,
    census: bool = False,
):
    """Run one driver invocation and collect rusage and proc metrics."""
    exe = BIN / f"driver_{arm}"
    cmd = [str(exe), str(BZ2), str(copies), route, "--warmup", str(warmup)]
    if verify:
        cmd += ["--verify", str(RAW)]
    if census:
        cmd += ["--census"]
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(proc.pid, 0)
    out = proc.stdout.read()
    err = proc.stderr.read()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"{arm} {route} failed (status={status}):\n{out}\n{err}")

    parsed = {}
    extra_lines = []
    for line in out.splitlines():
        if line.startswith("RESULT "):
            for tok in line.split()[1:]:
                k, v = tok.split("=", 1)
                parsed[k] = v
        else:
            extra_lines.append(line)
    parsed["proc_cpu_ms"] = f"{(ru.ru_utime + ru.ru_stime) * 1000.0:.3f}"
    parsed["ru_maxrss_kib"] = str(ru.ru_maxrss)
    parsed["arm"] = arm
    if copies == 4:
        assert int(parsed["bytes"]) == EXPECTED_BYTES_X4, f"bytes mismatch: {parsed}"
        assert int(parsed["blocks"]) == EXPECTED_BLOCKS_X4, f"blocks mismatch: {parsed}"
        assert int(parsed["fold"]) == EXPECTED_FOLD_X4, f"fold mismatch: {parsed}"
    return parsed, extra_lines


def summarize(rows, baseline: str = "stock"):
    """Print paired per-route summary statistics relative to baseline."""
    by_route = {}
    for r in rows:
        by_route.setdefault(r["route"], {}).setdefault(r["arm"], {})[int(r["round"])] = r

    for route, arms_map in by_route.items():
        if baseline not in arms_map:
            continue
        base_rounds = arms_map[baseline]
        print(f"\n=== Route: {route} (baseline={baseline}, rounds={len(base_rounds)}) ===")
        print(
            f"{'Arm':12s} {'CPU ms':>9s} {'CPU/U [min,max]':>24s} {'Wins':>6s} "
            f"{'Ticks/U':>8s} {'Wall/U':>8s} {'RSS MiB':>8s} {'RSS/U':>7s}"
        )
        for arm, rmap in arms_map.items():
            common = sorted(set(base_rounds) & set(rmap))
            cpus = [float(rmap[k]["proc_cpu_ms"]) for k in common]
            c_ratios = [
                float(rmap[k]["proc_cpu_ms"]) / float(base_rounds[k]["proc_cpu_ms"]) for k in common
            ]
            t_ratios = [
                float(rmap[k]["cpu_ticks"]) / max(1.0, float(base_rounds[k]["cpu_ticks"]))
                for k in common
            ]
            w_ratios = [
                float(rmap[k]["wall_ms"]) / float(base_rounds[k]["wall_ms"]) for k in common
            ]
            r_vals = [float(rmap[k]["vmhwm_kib"]) / 1024.0 for k in common]
            r_ratios = [
                float(rmap[k]["vmhwm_kib"]) / float(base_rounds[k]["vmhwm_kib"]) for k in common
            ]
            wins = sum(1 for x in c_ratios if x < 1.0)
            med_c = statistics.median(cpus)
            med_cr = statistics.median(c_ratios)
            med_tr = statistics.median(t_ratios)
            med_wr = statistics.median(w_ratios)
            med_rss = statistics.median(r_vals)
            med_rr = statistics.median(r_ratios)
            print(
                f"{arm:12s} {med_c:9.1f} {med_cr:7.4f} [{min(c_ratios):.4f},{max(c_ratios):.4f}] "
                f"{wins:2d}/{len(common):<2d} {med_tr:8.4f} {med_wr:8.4f} {med_rss:8.1f} {med_rr:7.4f}"
            )


def main():
    """Execute balanced randomized benchmark rounds and write TSV output."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--arms", required=True, help="Comma-separated arms")
    ap.add_argument("--routes", required=True, help="Comma-separated routes")
    ap.add_argument("--rounds", type=int, default=5)
    ap.add_argument("--copies", type=int, default=4)
    ap.add_argument("--warmup", type=int, default=1)
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--out", required=True, help="Output TSV filename under results/")
    args = ap.parse_args()

    arms = args.arms.split(",")
    routes = args.routes.split(",")
    RESULTS.mkdir(parents=True, exist_ok=True)
    out_path = RESULTS / args.out

    cols = [
        "round",
        "route",
        "arm",
        "proc_cpu_ms",
        "cpu_ticks",
        "main_run_ms",
        "main_wait_ms",
        "wall_ms",
        "vmhwm_kib",
        "ru_maxrss_kib",
        "minflt",
        "bytes",
        "blocks",
        "fold",
        "pool_fallback",
    ]
    rows = []
    rng = random.Random(20261212)

    with out_path.open("w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for rnd in range(1, args.rounds + 1):
            for route in routes:
                order = list(arms)
                rng.shuffle(order)
                for arm in order:
                    res, _ = run_one(
                        arm, route, copies=args.copies, warmup=args.warmup, verify=args.verify
                    )
                    res["round"] = str(rnd)
                    rows.append(res)
                    f.write("\t".join(res[c] for c in cols) + "\n")
                    f.flush()
                    print(
                        f"r{rnd} {route:7s} {arm:10s} cpu={res['proc_cpu_ms']:>8s}ms "
                        f"ticks={res['cpu_ticks']:>4s} wall={res['wall_ms']:>8s}ms "
                        f"hwm={int(res['vmhwm_kib']) / 1024:.1f}MiB",
                        flush=True,
                    )

    summarize(rows, baseline=arms[0])


if __name__ == "__main__":
    main()
