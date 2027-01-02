#!/usr/bin/env python3
"""Interleaved paired fresh-API benchmark comparing exact v0.5.42 vs candidate in both
Default (D) and JCC32 (J) layouts, with output verification strictly outside the clock.

Outputs raw JSONL + summary markdown/TSV with geometric mean ratio, median ratio,
paired 95% bootstrap CI, exact hash parity, and peak RSS (/usr/bin/time -v).
"""
import argparse
import json
import math
import os
import random
import re
import statistics
import subprocess
import sys


def run_once(exe: str, corpus: str, workers: int, measure_rss: bool = False):
    proc = subprocess.Popen(
        [exe, corpus, str(workers), "1"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    out = proc.stdout.read()
    err = proc.stderr.read()
    proc.stdout.close()
    proc.stderr.close()
    _, status, rusage = os.wait4(proc.pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"{exe} failed (status={status}): {err}")
    line = out.strip().splitlines()[-1].split()
    ms = float(line[0])
    h = line[1]
    rss_kb = rusage.ru_maxrss if measure_rss else None
    return ms, h, rss_kb


def bootstrap_geomean_ci(ratios, n_boot=4000, seed=42):
    rng = random.Random(seed)
    k = len(ratios)
    logs = [math.log(r) for r in ratios]
    gm = math.exp(sum(logs) / k)
    boots = []
    for _ in range(n_boot):
        s = sum(logs[rng.randrange(k)] for _ in range(k)) / k
        boots.append(math.exp(s))
    boots.sort()
    lo = boots[int(0.025 * n_boot)]
    hi = boots[int(0.975 * n_boot)]
    return gm, lo, hi


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin-dir", default="/tmp/c4-bench")
    ap.add_argument("--corpora-dir", default="/tmp/mibz2-corpora")
    ap.add_argument("--out-jsonl", required=True)
    ap.add_argument("--out-tsv", required=True)
    ap.add_argument("--rounds", type=int, default=11)
    ap.add_argument("--x4-rounds", type=int, default=7)
    ap.add_argument("--distinct-rounds", type=int, default=3)
    args = ap.parse_args()

    cells = [
        ("wikidata.bz2", 1, args.rounds),
        ("wikidata.bz2", 2, args.rounds),
        ("wikidata.bz2", 4, args.rounds),
        ("wikidata.bz2", 10, args.rounds),
        ("wikidata-x4.bz2", 4, args.x4_rounds),
        ("wikidata-x4.bz2", 10, args.x4_rounds),
        ("distinct-40blk.bz2", 4, args.rounds),
        ("wikidata-distinct.bz2", 4, args.distinct_rounds),
        ("text.bz2", 4, args.rounds),
        ("records.bz2", 4, args.rounds),
        ("random.bz2", 4, args.rounds),
        ("pattern.bz2", 4, args.rounds),
        ("onebyte.bz2", 4, args.rounds),
        ("runs.bz2", 4, args.rounds),
    ]

    os.makedirs(os.path.dirname(args.out_jsonl), exist_ok=True)
    tsv_rows = []
    with open(args.out_jsonl, "w") as jf:
        for layout in ["D", "J"]:
            base_exe = os.path.join(args.bin_dir, f"base_{layout}")
            cand_exe = os.path.join(args.bin_dir, f"cand_{layout}")
            for name, w, rounds in cells:
                corpus = os.path.join(args.corpora_dir, name)
                if not os.path.exists(corpus):
                    continue
                # 1 warm-up per side (untimed)
                _, hb0, rss_b = run_once(base_exe, corpus, w, measure_rss=True)
                _, hc0, rss_c = run_once(cand_exe, corpus, w, measure_rss=True)
                assert hb0 == hc0, f"HASH MISMATCH {layout} {name} w={w}: {hb0} vs {hc0}"

                tb, tc, pair_ratios = [], [], []
                for r in range(rounds):
                    if r % 2 == 0:
                        mb, hb, _ = run_once(base_exe, corpus, w)
                        mc, hc, _ = run_once(cand_exe, corpus, w)
                    else:
                        mc, hc, _ = run_once(cand_exe, corpus, w)
                        mb, hb, _ = run_once(base_exe, corpus, w)
                    assert hb == hb0 and hc == hb0, f"HASH DRIFT {layout} {name} w={w}"
                    tb.append(mb)
                    tc.append(mc)
                    pair_ratios.append(mc / mb)
                    jf.write(json.dumps({
                        "layout": layout, "corpus": name, "workers": w, "round": r,
                        "base_ms": mb, "cand_ms": mc, "ratio": mc / mb, "hash": hc,
                    }) + "\n")
                jf.flush()
                med_b = statistics.median(tb)
                med_c = statistics.median(tc)
                gm, lo, hi = bootstrap_geomean_ci(pair_ratios)
                rss_ratio = (rss_c / rss_b) if (rss_b and rss_c) else 0.0
                row = (layout, name, w, rounds, hb0, med_b, med_c, med_c / med_b, gm, lo, hi, rss_b or 0, rss_c or 0, rss_ratio)
                tsv_rows.append(row)
                print(
                    f"[{layout}] {name:21s} w={w:2d} n={rounds:2d} | "
                    f"base={med_b:7.2f}ms cand={med_c:7.2f}ms | "
                    f"med={med_c/med_b:.4f} gm={gm:.4f} [{lo:.4f},{hi:.4f}] | "
                    f"rss={rss_b}->{rss_c}kB ({rss_ratio:.4f})",
                    flush=True,
                )

    with open(args.out_tsv, "w") as tf:
        tf.write("layout\tcorpus\tworkers\trounds\thash\tbase_med_ms\tcand_med_ms\tmed_ratio\tgm_ratio\tci_lo\tci_hi\tbase_rss_kb\tcand_rss_kb\trss_ratio\n")
        for r in tsv_rows:
            tf.write(
                f"{r[0]}\t{r[1]}\t{r[2]}\t{r[3]}\t{r[4]}\t{r[5]:.3f}\t{r[6]:.3f}\t"
                f"{r[7]:.5f}\t{r[8]:.5f}\t{r[9]:.5f}\t{r[10]:.5f}\t{r[11]}\t{r[12]}\t{r[13]:.5f}\n"
            )


if __name__ == "__main__":
    main()
