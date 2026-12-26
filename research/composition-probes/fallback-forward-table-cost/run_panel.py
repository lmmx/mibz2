#!/usr/bin/env python3
"""Run paired fresh-process streaming benchmarks across base, aa, cand1, and cand2."""

import csv
import math
import random
import statistics
import subprocess as sp
import sys
import time
from collections import defaultdict
from pathlib import Path

# Student t 97.5% two-sided critical values
T95 = {
    4: 2.7764,
    5: 2.5706,
    6: 2.4469,
    7: 2.3646,
    8: 2.3060,
    9: 2.2622,
    11: 2.2010,
}

CELLS = [
    ("text-fresh", "0"),
    ("text-fresh", "w6"),
    ("text-fresh", "w10"),
    ("enwiki-fresh", "0"),
    ("enwiki-fresh", "w6"),
    ("enwiki-fresh", "w10"),
    ("pattern", "w10"),
    ("random", "w10"),
    ("wikidata", "w6"),
    ("wikidata", "w10"),
    ("wikidata", "10"),
]

ARMS = ("base", "aa", "cand1", "cand2")
ROUNDS = 6


def geo_ci(pairs):
    """Paired geometric mean ratio and two-sided 95% log-t interval."""
    logs = [math.log(a / b) for a, b in pairs if a > 0 and b > 0]
    n = len(logs)
    if n < 2:
        g = math.exp(sum(logs) / n) if logs else float("nan")
        return g, g, g
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - t * se), math.exp(mean + t * se)


def run_one(bin_path, bz2_path, mode, ref_len, ref_path):
    p = sp.run(
        [str(bin_path), str(bz2_path), mode, str(ref_len), str(ref_path)],
        capture_output=True,
        text=True,
        check=True,
    )
    vals = list(map(int, p.stdout.split()))
    assert len(vals) == 6 and vals[2] == ref_len, f"bad output: {p.stdout}"
    return vals  # wall_ns, workers, bytes, ticks, faults, rss_kib


def main():
    scratch = Path(sys.argv[1])
    out_tsv = Path(sys.argv[2])
    out_txt = Path(sys.argv[3])
    data_dir = scratch / "data"
    bins = {
        "base": scratch / "arms/base/target/release/examples/fwd_reader",
        "aa": scratch / "arms/base/target/release/examples/fwd_reader",
        "cand1": scratch / "arms/cand1/target/release/examples/fwd_reader",
        "cand2": scratch / "arms/cand2/target/release/examples/fwd_reader",
    }

    rng = random.Random(20261226)
    order = list(ARMS)
    rows = []
    with out_tsv.open("w") as f:
        wr = csv.writer(f, delimiter="\t", lineterminator="\n")
        wr.writerow("input mode round pos arm wall_ns workers bytes ticks faults rss_kib".split())
        for inp, mode in CELLS:
            bz2_p = data_dir / f"{inp}.bz2"
            ref_p = data_dir / f"{inp}.out"
            ref_len = ref_p.stat().st_size
            # Warmup 1 pass per arm (not recorded)
            for arm in ("base", "cand1", "cand2"):
                run_one(bins[arm], bz2_p, mode, ref_len, ref_p)
            print(f"=== {inp} mode={mode} ({ROUNDS} rounds) ===", flush=True)
            for r in range(ROUNDS):
                if r % 2 == 0:
                    rng.shuffle(order)
                else:
                    order.reverse()
                for pos, arm in enumerate(order):
                    time.sleep(0.25)
                    vals = run_one(bins[arm], bz2_p, mode, ref_len, ref_p)
                    rec = [inp, mode, r, pos, arm, *vals]
                    wr.writerow(rec)
                    rows.append(rec)
                    f.flush()

    # Score paired ratios against base
    by_cell_round = defaultdict(dict)
    by_cell_arm = defaultdict(list)
    for inp, mode, r, pos, arm, wall_ns, workers, nbytes, ticks, faults, rss_kib in rows:
        d = {
            "wall_ms": wall_ns / 1e6,
            "cpu_ms": ticks * 10.0,
            "rss_mib": rss_kib / 1024.0,
            "faults": faults,
            "bytes": nbytes,
        }
        by_cell_round[(inp, mode, r)][arm] = d
        by_cell_arm[(inp, mode, arm)].append(d)

    lines = []
    lines.append(f"Paired fresh-process streaming panel (VM 4-CPU Xeon Platinum 8581C, {ROUNDS} rounds/cell)")
    lines.append("Ratios are arm/base paired geometric means with two-sided 95% log-t intervals.")
    lines.append(f"{'input':13s} {'mode':4s} {'arm':6s} {'wall_ms':>8s} {'wall_r [95% CI]':>24s} {'cpu_ms':>7s} {'cpu_r [95% CI]':>24s} {'rss_MiB':>8s} {'rss_r [95% CI]':>24s} {'faults':>7s}")
    for inp, mode in CELLS:
        for arm in ARMS:
            ds = by_cell_arm[(inp, mode, arm)]
            wm = statistics.median(d["wall_ms"] for d in ds)
            cm = statistics.median(d["cpu_ms"] for d in ds)
            rm = statistics.median(d["rss_mib"] for d in ds)
            fm = statistics.median(d["faults"] for d in ds)
            if arm == "base":
                lines.append(f"{inp:13s} {mode:4s} {arm:6s} {wm:8.2f} {'1.0000':>24s} {cm:7.0f} {'1.0000':>24s} {rm:8.2f} {'1.0000':>24s} {fm:7.0f}")
            else:
                wp = [(by_cell_round[(inp, mode, r)][arm]["wall_ms"], by_cell_round[(inp, mode, r)]["base"]["wall_ms"]) for r in range(ROUNDS)]
                cp = [(by_cell_round[(inp, mode, r)][arm]["cpu_ms"], by_cell_round[(inp, mode, r)]["base"]["cpu_ms"]) for r in range(ROUNDS)]
                rp = [(by_cell_round[(inp, mode, r)][arm]["rss_mib"], by_cell_round[(inp, mode, r)]["base"]["rss_mib"]) for r in range(ROUNDS)]
                wg, wl, wh = geo_ci(wp)
                cg, cl, ch = geo_ci(cp)
                rg, rl, rh = geo_ci(rp)
                lines.append(
                    f"{inp:13s} {mode:4s} {arm:6s} {wm:8.2f} {f'{wg:.3f} [{wl:.3f},{wh:.3f}]':>24s} "
                    f"{cm:7.0f} {f'{cg:.3f} [{cl:.3f},{ch:.3f}]':>24s} "
                    f"{rm:8.2f} {f'{rg:.3f} [{rl:.3f},{rh:.3f}]':>24s} {fm:7.0f}"
                )
    report = "\n".join(lines) + "\n"
    out_txt.write_text(report)
    print("\n" + report)


if __name__ == "__main__":
    main()
