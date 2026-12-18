#!/usr/bin/env python3
"""Balanced randomized verification & paired benchmark runner for
`decoder-composition--bwt-interval-rle1-tilecrc-spell`.

Measures each trial in a fresh child process using `os.wait4` for exact
steal-immune `proc_cpu_ms = (ru_utime + ru_stime) * 1000`, plus timed-pass
`wall_ms`, `/proc/self/stat` `ticks`, `VmHWM` `rss_kib`, `minflt`, `bytes`,
and LE64 `fold`.
"""
from __future__ import annotations

import math
import os
import random
import statistics
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
BIN_DIR = Path("/tmp/bwt-rle1-peer1/build/bin")
CORPUS_BZ2 = Path("/tmp/bwt-rle1-peer1/corpus/wikidata.bz2")
CORPUS_RAW = Path("/tmp/bwt-rle1-peer1/corpus/wikidata.raw")
EDGE_DIR = Path("/tmp/bwt-rle1-peer1/edge")
RESULTS_DIR = PROBE_DIR / "results"


def run_child_wait4(cmd: list[str]) -> tuple[str, float]:
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, rusage = os.wait4(p.pid, 0)
    out = p.stdout.read() if p.stdout else ""
    err = p.stderr.read() if p.stderr else ""
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\nstdout:\n{out}\nstderr:\n{err}")
    cpu_ms = (rusage.ru_utime + rusage.ru_stime) * 1000.0
    return out, cpu_ms


def parse_kv(line: str) -> dict[str, str]:
    kv: dict[str, str] = {}
    for tok in line.strip().split()[1:]:
        if "=" in tok:
            k, v = tok.split("=", 1)
            kv[k] = v
    return kv


def t_crit_95(df: int) -> float:
    table = {
        1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
        6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
        11: 2.201, 12: 2.179, 15: 2.131, 20: 2.086,
    }
    if df in table:
        return table[df]
    return 1.96


def geom_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios]
    m = statistics.mean(logs)
    if len(logs) < 2:
        g = math.exp(m)
        return g, g, g
    sd = statistics.stdev(logs)
    se = sd / math.sqrt(len(logs))
    t = t_crit_95(len(logs) - 1)
    return math.exp(m), math.exp(m - t * se), math.exp(m + t * se)


def cmd_verify(arms: list[str]) -> None:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    # 1. Wikidata x1 byte-for-byte parity across seq, bz_w2, pool_w2
    rows: list[str] = ["arm\tcheck\troute\tstatus\tbytes\tfold"]
    for arm in arms:
        exe = str(BIN_DIR / arm)
        for route in ["seq", "bz_w2", "pool_w2"]:
            out, _ = run_child_wait4([exe, "verify", str(CORPUS_BZ2), str(CORPUS_RAW), "1", route])
            kv = parse_kv(out.strip().splitlines()[-1])
            rows.append(f"{arm}\twikidata_x1\t{route}\tPASS\t{kv['bytes']}\t{kv['fold']}")
            print(f"[verify] {arm:8s} wikidata_x1 {route:8s} PASS bytes={kv['bytes']} fold={kv['fold']}", flush=True)

    # 2. Synthetic edge + 48 malformed streams: compare exact error signatures vs S
    ref_sigs: list[str] | None = None
    for arm in arms:
        exe = str(BIN_DIR / arm)
        out, _ = run_child_wait4([exe, "edge", str(EDGE_DIR)])
        lines = [ln for ln in out.splitlines() if ln.startswith("BAD\t")]
        if ref_sigs is None:
            ref_sigs = lines
        else:
            if lines != ref_sigs:
                for i, (a, b) in enumerate(zip(ref_sigs, lines)):
                    if a != b:
                        raise AssertionError(f"Malformed mismatch on {arm} row {i}:\n  S:   {a}\n  {arm}: {b}")
                raise AssertionError(f"Malformed line count mismatch on {arm}")
        rows.append(f"{arm}\tedge_malformed\tall3\tPASS\t14_valid\t48_bad")
        print(f"[verify] {arm:8s} edge+malformed (14 valid + 48 bad x 3 routes) PASS", flush=True)

    (RESULTS_DIR / "verify.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")


def cmd_bench(name: str, arms: list[str], routes: list[str], rounds: int, copies: int, seed: int, bz2_path: Path = CORPUS_BZ2, exp_bytes: int | None = None) -> None:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    if exp_bytes is None:
        exp_bytes = CORPUS_RAW.stat().st_size * copies
    rng = random.Random(seed)
    tsv_path = RESULTS_DIR / f"{name}.tsv"
    header = "round\troute\tarm\tproc_cpu_ms\twall_ms\tticks\trss_kib\tminflt\tbytes\tfold\tdiag"
    lines = [header]
    data: dict[tuple[str, str], list[dict[str, float]]] = {(r, a): [] for r in routes for a in arms}

    for rnd in range(1, rounds + 1):
        route_order = list(routes)
        rng.shuffle(route_order)
        for route in route_order:
            arm_order = list(arms)
            rng.shuffle(arm_order)
            for arm in arm_order:
                exe = str(BIN_DIR / arm)
                out, cpu_ms = run_child_wait4([
                    exe, "bench", str(bz2_path), str(copies), route, str(exp_bytes),
                ])
                bench_line = [ln for ln in out.splitlines() if ln.startswith("BENCH ")][0]
                diag_lines = [ln for ln in out.splitlines() if ln.startswith("DIAG ")]
                diag_str = diag_lines[0] if diag_lines else ""
                kv = parse_kv(bench_line)
                wall_ms = int(kv["wall_ns"]) / 1e6
                ticks = int(kv["ticks"])
                rss_kib = int(kv["rss_kib"])
                minflt = int(kv["minflt"])
                nb = int(kv["bytes"])
                fold = kv["fold"]
                data[(route, arm)].append({
                    "cpu": cpu_ms,
                    "wall": wall_ms,
                    "ticks": float(ticks),
                    "rss": float(rss_kib),
                    "minflt": float(minflt),
                })
                lines.append(
                    f"{rnd}\t{route}\t{arm}\t{cpu_ms:.3f}\t{wall_ms:.3f}\t{ticks}\t{rss_kib}\t{minflt}\t{nb}\t{fold}\t{diag_str}"
                )
                print(
                    f"[{name} r{rnd}/{rounds}] {route:8s} {arm:10s} cpu={cpu_ms:7.1f}ms wall={wall_ms:7.1f}ms ticks={ticks:4d} rss={rss_kib/1024:5.1f}MiB",
                    flush=True,
                )
        # Flush after every round so results survive interruption
        tsv_path.write_text("\n".join(lines) + "\n", encoding="utf-8")

    # Print paired summary vs first arm (S)
    base = arms[0]
    print(f"\n=== Paired Summary ({name}, {rounds} rounds, baseline={base}) ===")
    print(f"{'route':8s} {'arm':10s} {'med_cpu':>8s} {'cpu/base [95% CI]':>26s} {'wins':>5s} {'wall/base':>10s} {'ticks/base':>10s} {'rss_MiB':>8s} {'rss/base':>8s}")
    for route in routes:
        b_rows = data[(route, base)]
        for arm in arms:
            a_rows = data[(route, arm)]
            med_cpu = statistics.median([x["cpu"] for x in a_rows])
            med_rss = statistics.median([x["rss"] for x in a_rows]) / 1024.0
            c_ratios = [a["cpu"] / b["cpu"] for a, b in zip(a_rows, b_rows)]
            w_ratios = [a["wall"] / b["wall"] for a, b in zip(a_rows, b_rows)]
            t_ratios = [a["ticks"] / max(1.0, b["ticks"]) for a, b in zip(a_rows, b_rows)]
            r_ratios = [a["rss"] / b["rss"] for a, b in zip(a_rows, b_rows)]
            cg, clo, chi = geom_ci(c_ratios)
            wg, _, _ = geom_ci(w_ratios)
            tg, _, _ = geom_ci(t_ratios)
            rg, _, _ = geom_ci(r_ratios)
            wins = sum(1 for r in c_ratios if r < 1.0)
            print(
                f"{route:8s} {arm:10s} {med_cpu:8.1f} {cg:7.4f} [{clo:.4f}, {chi:.4f}] {wins:2d}/{rounds:<2d} {wg:10.4f} {tg:10.4f} {med_rss:8.1f} {rg:8.4f}"
            )


def main() -> None:
    mode = sys.argv[1]
    if mode == "verify":
        arms = sys.argv[2].split(",")
        cmd_verify(arms)
    elif mode == "bench":
        # bench <name> <arms_csv> <routes_csv> <rounds> <copies> <seed> [bz2_path] [exp_bytes]
        name = sys.argv[2]
        arms = sys.argv[3].split(",")
        routes = sys.argv[4].split(",")
        rounds = int(sys.argv[5])
        copies = int(sys.argv[6])
        seed = int(sys.argv[7])
        bz2_path = Path(sys.argv[8]) if len(sys.argv) > 8 else CORPUS_BZ2
        exp_bytes = int(sys.argv[9]) if len(sys.argv) > 9 else None
        cmd_bench(name, arms, routes, rounds, copies, seed, bz2_path, exp_bytes)
    else:
        raise SystemExit(f"unknown mode: {mode}")


if __name__ == "__main__":
    main()
