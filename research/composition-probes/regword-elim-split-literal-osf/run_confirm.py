#!/usr/bin/env python3
"""Interleaved paired uninstrumented 2x2 factorial confirmation harness."""
import bz2
import collections
import math
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN_DIR = ROOT / "target" / "regword-stage" / "confirm" / "target" / "release"
DATA_DIR = HERE / "data"
DATA_DIR.mkdir(exist_ok=True)

ARMS = ["confirm_stock", "confirm_ordered", "confirm_packed", "confirm_ord_packed"]

# Student t critical values (two-sided 95%) for df = 1..20
T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
}

def run_one(arm: str, mode: str, bz2_path: str, copies: int, workers: int) -> tuple[float, int, str, int]:
    exe = str(BIN_DIR / arm)
    out = subprocess.check_output([exe, mode, bz2_path, str(copies), str(workers), "1"], text=True).strip()
    parts = out.splitlines()[-1].split("\t")
    return float(parts[1]), int(parts[2]), parts[3], int(parts[4])

def paired_stats(a_vals: list[float], b_vals: list[float]):
    """Compute geometric mean of b/a, descriptive 95% t-CI, and win count (b < a)."""
    n = len(a_vals)
    logs = [math.log(b / a) for a, b in zip(a_vals, b_vals)]
    mean_l = sum(logs) / n
    gm = math.exp(mean_l)
    if n > 1:
        var = sum((x - mean_l) ** 2 for x in logs) / (n - 1)
        se = math.sqrt(var / n)
        tcrit = T95.get(n - 1, 2.0)
        lo, hi = math.exp(mean_l - tcrit * se), math.exp(mean_l + tcrit * se)
    else:
        lo = hi = gm
    wins = sum(1 for a, b in zip(a_vals, b_vals) if b < a)
    return gm, lo, hi, wins, n

def make_synthetic_guard(tmpdir: Path) -> list[tuple[str, Path]]:
    tmpdir.mkdir(parents=True, exist_ok=True)
    cases = []
    rng = random.Random(20261215)
    blobs = {
        "synth_random_400k": bytes(rng.getrandbits(8) for _ in range(400_000)),
        "synth_runs_1m": (b"A" * 200 + b"B" * 17 + b"C" * 500 + b"xyz") * 1400,
        "synth_dense_xml_1m": (
            b"<page><title>Q12345</title><text>The quick brown fox jumps over the lazy dog 0123456789.</text></page>\n"
            * 10000
        ),
        "synth_single_byte_100k": b"\x2a" * 100_000,
        "synth_tiny_17b": b"hello mibz2 world",
    }
    for name, raw in blobs.items():
        p = tmpdir / f"{name}.bz2"
        if not p.exists():
            p.write_bytes(bz2.compress(raw, compresslevel=9))
        cases.append((name, p))
    return cases

def main():
    bz2_path = sys.argv[1] if len(sys.argv) > 1 else "/tmp/bench-peer2/wikidata.bz2"
    raw_tsv = DATA_DIR / "confirm_uninstrumented.tsv"
    summary_txt = DATA_DIR / "confirm_summary.txt"

    # Contracts: (label, mode, copies, workers, rounds)
    contracts = [
        ("pool_1w_x1", "pool", 1, 1, 4),
        ("pool_2w_x1", "pool", 1, 2, 4),
        ("whole_2t_x1", "whole", 1, 2, 4),
        ("seq_1t_x1", "seq", 1, 1, 2),
    ]

    tsv_lines = ["contract\tround\tarm\twall_ms\tbytes\thash\tvm_hwm_kb"]
    summary_lines = []

    for label, mode, copies, workers, rounds in contracts:
        # Warmup once
        ref_ms, ref_bytes, ref_hash, _ = run_one("confirm_stock", mode, bz2_path, copies, workers)
        by_arm = collections.defaultdict(list)
        rss_by_arm = collections.defaultdict(list)
        for r in range(rounds):
            order = list(ARMS)
            if r % 2 == 1:
                order.reverse()
            for arm in order:
                ms, nbytes, h, hwm = run_one(arm, mode, bz2_path, copies, workers)
                assert nbytes == ref_bytes and h == ref_hash, f"MISMATCH {label} {arm}: {nbytes}/{h} vs {ref_bytes}/{ref_hash}"
                by_arm[arm].append(ms)
                rss_by_arm[arm].append(hwm)
                tsv_lines.append(f"{label}\t{r}\t{arm}\t{ms:.3f}\t{nbytes}\t{h}\t{hwm}")

        summary_lines.append(f"\n=== {label} (rounds={rounds}, bytes={ref_bytes}, hash={ref_hash}) ===")
        summary_lines.append(
            f"{'arm':20s} {'med_ms':>9s} {'mean_ms':>9s} {'gm_vs_stk':>10s} {'ci95':>19s} {'wins':>7s} {'gm_vs_ord':>10s} {'rss_kb':>9s}"
        )
        for arm in ARMS:
            med = statistics.median(by_arm[arm])
            mean = statistics.mean(by_arm[arm])
            rss = int(statistics.median(rss_by_arm[arm]))
            gm_s, lo_s, hi_s, wins_s, n_s = paired_stats(by_arm["confirm_stock"], by_arm[arm])
            gm_o, _, _, _, _ = paired_stats(by_arm["confirm_ordered"], by_arm[arm])
            summary_lines.append(
                f"{arm:20s} {med:9.2f} {mean:9.2f} {gm_s:10.4f} [{lo_s:.4f}, {hi_s:.4f}] {wins_s:3d}/{n_s:<3d} {gm_o:10.4f} {rss:9d}"
            )

    # Off-Wikidata synthetic stress guard
    summary_lines.append("\n=== Synthetic Off-Wikidata Guard (3-round median, pool 1W, exact hash parity) ===")
    for name, spath in make_synthetic_guard(Path("/tmp/bench-peer2/synth")):
        vals = collections.defaultdict(list)
        ref_b = ref_h = None
        for r in range(3):
            order = list(ARMS) if r % 2 == 0 else list(reversed(ARMS))
            for arm in order:
                ms, nbytes, h, hwm = run_one(arm, "pool", str(spath), 1, 1)
                if ref_b is None:
                    ref_b, ref_h = nbytes, h
                assert nbytes == ref_b and h == ref_h, f"SYNTH MISMATCH {name} {arm}"
                vals[arm].append(ms)
                tsv_lines.append(f"{name}\t{r}\t{arm}\t{ms:.3f}\t{nbytes}\t{h}\t{hwm}")
        stk = statistics.median(vals["confirm_stock"])
        pk = statistics.median(vals["confirm_packed"])
        op = statistics.median(vals["confirm_ord_packed"])
        summary_lines.append(
            f"  {name:24s} bytes={ref_b:9d} hash={ref_h}  stock={stk:7.2f}ms  packed={pk:7.2f}ms ({pk/stk:.3f}x)  ord_packed={op:7.2f}ms ({op/stk:.3f}x)"
        )

    raw_tsv.write_text("\n".join(tsv_lines) + "\n")
    summary_text = "\n".join(summary_lines).lstrip() + "\n"
    summary_txt.write_text(summary_text)
    print(summary_text)

if __name__ == "__main__":
    main()
