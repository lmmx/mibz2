#!/usr/bin/env python3
"""Paired, interleaved, rotated benchmark runner for front-half-0535-stages.

Verifies exact length and FNV-1a hash on every single run; computes paired geometric
mean ratios and 95% bootstrap confidence intervals across rounds.
"""
import math
import random
import statistics
import subprocess
import sys
from pathlib import Path

BINS = Path("/home/antigravity/.gemini/jetski/brain/f3dec31efdf76500c3159d1288056a17/scratch/bins")
CORP = Path("/home/antigravity/.gemini/jetski/brain/f3dec31efdf76500c3159d1288056a17/scratch/corpora")

EXPECTED = {
    "wikidata.bz2": (209700196, "7e03818a3b10adaa"),
    "distinct_c00_250.bz2": (180900000, "40ac8ffdea33f649"),
    "distinct_c07_250.bz2": (214200000, "926b4e6e1db76117"),
}


def run_once(binary: Path, mode: str, threads: int, corpus: Path) -> float:
    out = subprocess.check_output(
        [str(binary), "bench-once", mode, str(threads), str(corpus)],
        text=True,
    ).strip()
    parts = out.split("\t")
    ms = float(parts[2])
    length = int(parts[3])
    h = parts[4]
    exp_len, exp_h = EXPECTED[corpus.name]
    assert length == exp_len and h == exp_h, f"EXACTNESS FAIL {binary.name} {corpus.name}: {(length, h)} != {(exp_len, exp_h)}"
    return ms


def boot_ci_ratio(base_vals, cand_vals, seed=42, nboot=4000):
    logs = [math.log(c / b) for b, c in zip(base_vals, cand_vals)]
    mean_log = statistics.mean(logs)
    rng = random.Random(seed)
    n = len(logs)
    samples = sorted(
        math.exp(sum(logs[rng.randrange(n)] for _ in range(n)) / n)
        for _ in range(nboot)
    )
    lo = samples[int(0.025 * nboot)]
    hi = samples[int(0.975 * nboot)]
    wins = sum(1 for c, b in zip(cand_vals, base_vals) if c < b)
    return math.exp(mean_log), lo, hi, wins, n


def run_suite(build: str, mode: str, threads: int, corpus_name: str, arms, rounds: int, out_tsv):
    corpus = CORP / corpus_name
    data = {a: [] for a in arms}
    for r in range(rounds):
        order = arms[r % len(arms):] + arms[:r % len(arms)]
        if r % 2 == 1:
            order = list(reversed(order))
        for a in order:
            ms = run_once(BINS / f"{a}_{build}", mode, threads, corpus)
            data[a].append(ms)
            out_tsv.write(f"{build}\t{mode}\t{threads}\t{corpus_name}\t{r}\t{a}\t{ms:.3f}\n")
    out_tsv.flush()
    bname = arms[0]
    bmed = statistics.median(data[bname])
    print(f"=== {build:7s} | {mode:9s} t={threads:2d} | {corpus_name:22s} | {rounds} paired rounds ===")
    for a in arms:
        med = statistics.median(data[a])
        if a == bname:
            print(f"  {a:8s}: median={med:7.2f} ms  (baseline)")
        else:
            gm, lo, hi, wins, n = boot_ci_ratio(data[bname], data[a])
            print(f"  {a:8s}: median={med:7.2f} ms  ratio={gm:.4f} [{lo:.4f}, {hi:.4f}]  wins={wins}/{n}")


def main():
    rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 16
    tsv_path = Path("research/composition-probes/front-half-0535-stages/results/paired_timings.tsv")
    with open(tsv_path, "w") as f:
        f.write("build\tmode\tthreads\tcorpus\tround\tarm\tms\n")
        for build in ["default", "jcc32"]:
            for corpus_name in ["wikidata.bz2", "distinct_c00_250.bz2", "distinct_c07_250.bz2"]:
                run_suite(build, "direct_i9", 10, corpus_name, ["base", "m2", "m12", "m123", "m123b"], rounds, f)
        # Also verify non-regression / gain of M1b on par_fused and stream_i9!
        for build in ["default", "jcc32"]:
            run_suite(build, "par_fused", 4, "wikidata.bz2", ["base", "m123b"], rounds, f)
            run_suite(build, "stream_i9", 8, "wikidata.bz2", ["base", "m123b"], rounds, f)
            run_suite(build, "par_fused", 4, "distinct_c00_250.bz2", ["base", "m123b"], max(8, rounds // 2), f)


if __name__ == "__main__":
    main()
