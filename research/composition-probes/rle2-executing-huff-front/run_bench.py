#!/usr/bin/env python3
"""Reproducible paired confirmation suite (BASE + JCC-32B) and Callgrind attribution for
rle2-executing-huff-front (Attempts 1, 2, and 3)."""

import math
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT_BIN = ROOT / "target" / "rle2-executing-huff-front"
RESULTS_DIR = PROBE_DIR / "results"
RESULTS_DIR.mkdir(parents=True, exist_ok=True)

SCR = Path(
    os.environ.get(
        "MIBZ2_SCRATCH",
        "/home/antigravity/.gemini/jetski/brain/09b9bf008e504d1abe0ce400c9ef967e/scratch",
    )
)

CORPORA = {
    "wikidata": SCR / "corpora" / "wikidata.bz2",
    "wikidata_x4": SCR / "corpora" / "wikidata_x4.bz2",
    "text": ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
    "runs": ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "pattern": ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
    "records": ROOT / "research/pooled-division/corpora/records.bz2",
    "random": ROOT / "research/pooled-division/corpora/random.bz2",
}


def parse_kv(line: str) -> dict:
    out = {}
    for tok in line.strip().split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            out[k] = v
    return out


def run_driver(build: str, cmd: list[str], pin_cpu0: bool = True) -> dict:
    bin_path = OUT_BIN / f"driver_{build}"
    argv = (["taskset", "-c", "0"] if pin_cpu0 else []) + [str(bin_path), *cmd]
    proc = subprocess.run(argv, capture_output=True, text=True, check=True)
    for line in reversed(proc.stdout.strip().splitlines()):
        if "cpu_ms=" in line:
            kv = parse_kv(line)
            return {
                "cpu_ms": float(kv["cpu_ms"]),
                "wall_ms": float(kv["wall_ms"]),
                "rss_kib": int(kv["rss_kib"]),
            }
    raise RuntimeError(f"no metrics line from {argv}: {proc.stdout}")


def order_ci95(ratios: list[float]) -> tuple[float, float, float]:
    s = sorted(ratios)
    n = len(s)
    med = statistics.median(s)
    # Exact symmetric binomial order-statistic >=95% CI:
    # n=9 -> (1, 7) gives 96.1%; n=7 -> (0, 6) gives 98.4%; n=5 -> (0, 4) gives 93.8%
    if n >= 11:
        lo, hi = s[2], s[n - 3]
    elif n >= 9:
        lo, hi = s[1], s[n - 2]
    else:
        lo, hi = s[0], s[n - 1]
    return med, lo, hi


def paired_experiment(
    rows: list[dict],
    build: str,
    mode: str,
    corpus: str,
    base_arm: str,
    cand_arms: list[str],
    rounds: int,
    extra_args: list[str],
    pin_cpu0: bool = True,
):
    cpath = str(CORPORA[corpus])
    data = {a: [] for a in [base_arm, *cand_arms]}
    for r in range(rounds):
        order = [base_arm, *cand_arms] if (r % 2 == 0) else [*reversed(cand_arms), base_arm]
        for arm in order:
            res = run_driver(build, [mode, arm, cpath, *extra_args], pin_cpu0=pin_cpu0)
            data[arm].append(res)

    base_cpu = [x["cpu_ms"] for x in data[base_arm]]
    base_wall = [x["wall_ms"] for x in data[base_arm]]
    base_rss = statistics.median([x["rss_kib"] for x in data[base_arm]])
    base_med_cpu = statistics.median(base_cpu)
    base_med_wall = statistics.median(base_wall)

    for arm in cand_arms:
        c_cpu = [x["cpu_ms"] for x in data[arm]]
        c_wall = [x["wall_ms"] for x in data[arm]]
        c_rss = statistics.median([x["rss_kib"] for x in data[arm]])
        cpu_ratios = [c / b for c, b in zip(c_cpu, base_cpu)]
        wall_ratios = [c / b for c, b in zip(c_wall, base_wall)]
        med_r, lo_r, hi_r = order_ci95(cpu_ratios)
        med_w, lo_w, hi_w = order_ci95(wall_ratios)
        wins = sum(1 for r in cpu_ratios if r < 1.0)
        row = {
            "build": build,
            "mode": mode,
            "corpus": corpus,
            "extra": ",".join(extra_args),
            "base": base_arm,
            "arm": arm,
            "n": rounds,
            "base_cpu_ms": f"{base_med_cpu:.3f}",
            "arm_cpu_ms": f"{statistics.median(c_cpu):.3f}",
            "cpu_ratio": f"{med_r:.4f}",
            "cpu_ci95": f"[{lo_r:.4f},{hi_r:.4f}]",
            "base_wall_ms": f"{base_med_wall:.3f}",
            "arm_wall_ms": f"{statistics.median(c_wall):.3f}",
            "wall_ratio": f"{med_w:.4f}",
            "wins": f"{wins}/{rounds}",
            "base_rss_kib": int(base_rss),
            "arm_rss_kib": int(c_rss),
        }
        rows.append(row)
        print(
            f"[{build:5s}] {mode:5s} {corpus:11s} {arm:12s} vs {base_arm}: "
            f"cpu={row['arm_cpu_ms']}/{row['base_cpu_ms']} ms ratio={row['cpu_ratio']} "
            f"CI95={row['cpu_ci95']} wins={row['wins']} wall_r={row['wall_ratio']} "
            f"rss={row['arm_rss_kib']}/{row['base_rss_kib']} KiB",
            flush=True,
        )


def run_callgrind(cg_rows: list[dict], mode: str, arm: str, corpus: str):
    bin_path = OUT_BIN / "driver_stock"
    out_file = SCR / f"cg_final_{mode}_{arm}_{corpus}.out"
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--cache-sim=yes",
        "--branch-sim=yes",
        "--D1=32768,8,64",
        "--LL=33554432,16,64",
        f"--callgrind-out-file={out_file}",
        str(bin_path),
        mode,
        arm,
        str(CORPORA[corpus]),
        "1",
    ]
    subprocess.run(cmd, capture_output=True, text=True, check=True)
    events = None
    summary = None
    for ln in out_file.read_text().splitlines():
        if ln.startswith("events:"):
            events = ln.split()[1:]
        elif ln.startswith("summary:"):
            summary = [int(x) for x in ln.split()[1:]]
    mp = dict(zip(events, summary))
    row = {
        "mode": mode,
        "corpus": corpus,
        "arm": arm,
        "Ir": mp["Ir"],
        "Dr": mp["Dr"],
        "Dw": mp["Dw"],
        "D1mr": mp["D1mr"],
        "D1mw": mp["D1mw"],
        "DLmr": mp["DLmr"],
        "DLmw": mp["DLmw"],
        "Bc": mp["Bc"],
        "Bcm": mp["Bcm"],
    }
    cg_rows.append(row)
    print(
        f"[CG] {mode:5s} {corpus:7s} {arm:10s}: Ir={row['Ir']:,} Dr={row['Dr']:,} Dw={row['Dw']:,} "
        f"D1mr={row['D1mr']:,} D1mw={row['D1mw']:,} DLmw={row['DLmw']:,} Bc={row['Bc']:,} Bcm={row['Bcm']:,}",
        flush=True,
    )


def main():
    rows = []
    for build in ["stock", "jcc32"]:
        # Attempts 1 & 2 locked confirmation on wikidata stage (n=5)
        paired_experiment(rows, build, "stage", "wikidata", "s0", ["r1", "p32_ymm", "p32_leaf"], 5, ["1"])
        # Attempt 3: huff-only across wikidata + guards (n=9)
        paired_experiment(rows, build, "huff", "wikidata", "s0", ["h1l_u10", "h2l_reg"], 9, ["1"])
        paired_experiment(rows, build, "huff", "text", "s0", ["h2l_reg"], 9, ["5"])
        paired_experiment(rows, build, "huff", "records", "s0", ["h2l_u10", "h2l_reg"], 9, ["5"])
        paired_experiment(rows, build, "huff", "random", "s0", ["h2l_u10", "h2l_reg"], 9, ["5"])
        # Attempt 3: combined huff+MTF stage on wikidata (n=9)
        paired_experiment(rows, build, "stage", "wikidata", "s0", ["h2l_reg"], 9, ["1"])
        # Attempt 3: fully paid equal-core pool w=1 (pinned) and w=2 (unpinned) on wikidata (n=9) + wikidata_x4 w=2 (n=5)
        paired_experiment(rows, build, "pool", "wikidata", "s0", ["pshl_2l_reg"], 9, ["1", "1"], pin_cpu0=True)
        paired_experiment(rows, build, "pool", "wikidata", "s0", ["pshl_2l_reg"], 9, ["2", "1"], pin_cpu0=False)
        paired_experiment(rows, build, "pool", "wikidata_x4", "s0", ["pshl_2l_reg"], 5, ["2", "1"], pin_cpu0=False)

    # Save confirmation.tsv
    cols = list(rows[0].keys())
    with (RESULTS_DIR / "confirmation.tsv").open("w") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(str(r[c]) for c in cols) + "\n")

    # Deterministic Callgrind attribution
    cg_rows = []
    for arm in ["s0", "r1", "p32_ymm", "p32_leaf", "h2l_reg"]:
        run_callgrind(cg_rows, "stage", arm, "text")
    for arm in ["s0", "h1l_u10", "h2l_reg"]:
        run_callgrind(cg_rows, "huff", arm, "text")
    for arm in ["s0", "h2l_u10", "h2l_reg"]:
        run_callgrind(cg_rows, "huff", arm, "records")

    cg_cols = list(cg_rows[0].keys())
    with (RESULTS_DIR / "callgrind.tsv").open("w") as f:
        f.write("\t".join(cg_cols) + "\n")
        for r in cg_rows:
            f.write("\t".join(str(r[c]) for c in cg_cols) + "\n")

    print("SAVED:", RESULTS_DIR / "confirmation.tsv", RESULTS_DIR / "callgrind.tsv")


if __name__ == "__main__":
    main()
