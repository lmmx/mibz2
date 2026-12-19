#!/usr/bin/env python3
"""Attempt 1 screen: compose hot-loop keepers (elim V6 + spell P6/T5) + calling-thread fused settle.

Builds separate release `examples/ab` binaries for:
  - base     (default features, stock master)
  - elim     (big-leap-elim)
  - spell    (big-leap-spell)
  - settle1t (big-leap-settle-1t)
  - compose  (big-leap-compose = elim + spell + settle1t)

in both `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds,
verifies 100% output hash parity on wikidata_x4.bz2 and text_x4.bz2, and computes paired
medians across interleaved rotated rounds.
"""

import json
import os
import shutil
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT_DIR = Path(__file__).resolve().parent / "results" / "attempt1"
BIN_DIR = Path("/tmp/big-leap-bins/attempt1")

ARMS = [
    ("base", []),
    ("elim", ["--features", "big-leap-elim"]),
    ("spell", ["--features", "big-leap-spell"]),
    ("settle1t", ["--features", "big-leap-settle-1t"]),
    ("compose", ["--features", "big-leap-compose"]),
]

BUILDS = [
    ("default", ""),
    ("jcc32", "-C llvm-args=-x86-branches-within-32B-boundaries"),
]


def build_bins():
    BIN_DIR.mkdir(parents=True, exist_ok=True)
    for bname, rustflags in BUILDS:
        bdir = BIN_DIR / bname
        bdir.mkdir(parents=True, exist_ok=True)
        env = os.environ.copy()
        if rustflags:
            env["RUSTFLAGS"] = rustflags
        else:
            env.pop("RUSTFLAGS", None)
        tdir = Path(f"/tmp/big-leap-target/{bname}")
        env["CARGO_TARGET_DIR"] = str(tdir)
        for aname, feat_args in ARMS:
            dest = bdir / f"ab-{aname}"
            if dest.exists() and os.environ.get("REBUILD") != "1":
                print(f"[skip] {bname}/{aname} exists", flush=True)
                continue
            cmd = ["cargo", "build", "--release", "--example", "ab"] + feat_args
            print(f"[build] {bname}/{aname}: {' '.join(cmd)}", flush=True)
            subprocess.run(cmd, cwd=ROOT, env=env, check=True)
            shutil.copy2(tdir / "release" / "examples" / "ab", dest)


def run_cell(bname: str, cell_name: str, mode: str, threads: int, corpus: Path, rounds: int):
    bdir = BIN_DIR / bname
    driver = bdir / "ab-base"
    out_jsonl = OUT_DIR / f"{bname}_{cell_name}.jsonl"
    if out_jsonl.exists():
        out_jsonl.unlink()
    arm_specs = [f"{mode}@{bdir / ('ab-' + aname)}" for aname, _ in ARMS]
    cmd = [
        str(driver),
        "run",
        str(out_jsonl),
        "--arms",
        ",".join(arm_specs),
        "--threads",
        str(threads),
        "--rounds",
        str(rounds),
        "--settle",
        "0",
        "--max-busy",
        "1.5",
        str(corpus),
    ]
    if threads == 1:
        cmd += ["--pin", "1"]
    else:
        cmd += ["--spread"]
    print(f"[run] {bname} {cell_name} ({mode} {threads}T x{rounds}): {corpus.name}", flush=True)
    subprocess.run(cmd, cwd=ROOT, check=True)
    return out_jsonl


def summarize(bname: str, cell_name: str, jsonl_path: Path):
    rows = [json.loads(line) for line in jsonl_path.read_text().splitlines() if line.strip()]
    # Map full arm string back to short name
    by_round = defaultdict(dict)
    hashes = set()
    for r in rows:
        if r.get("termination") != "success":
            raise RuntimeError(f"Non-success in {jsonl_path}: {r}")
        hashes.add(r["hash"])
        arm_str = r["arm"]
        short = arm_str.rsplit("ab-", 1)[-1]
        by_round[r["round"]][short] = r
    if len(hashes) != 1:
        raise RuntimeError(f"HASH MISMATCH in {jsonl_path}: {hashes}")
    rounds = sorted(by_round.keys())
    print(f"\n=== {bname} | {cell_name} (rounds={len(rounds)}, hash={next(iter(hashes))}) ===")
    print(f"{'arm':<10} {'med_ms':>9} {'vs_base':>9} {'min-max':>17} {'cpu_vs_base':>12} {'rss_MiB':>9}")
    base_med = statistics.median([by_round[rd]["base"]["wall"] * 1000.0 for rd in rounds])
    ratios_out = {}
    for aname, _ in ARMS:
        walls = [by_round[rd][aname]["wall"] * 1000.0 for rd in rounds]
        w_med = statistics.median(walls)
        p_ratios = [by_round[rd][aname]["wall"] / by_round[rd]["base"]["wall"] for rd in rounds]
        c_ratios = [by_round[rd][aname]["cpu"] / by_round[rd]["base"]["cpu"] for rd in rounds]
        rss_mib = statistics.median([by_round[rd][aname]["rss_kb"] / 1024.0 for rd in rounds])
        pr_med = statistics.median(p_ratios)
        cr_med = statistics.median(c_ratios)
        ratios_out[aname] = (w_med, pr_med, min(p_ratios), max(p_ratios), cr_med, rss_mib)
        print(
            f"{aname:<10} {w_med:9.2f} {pr_med:9.4f} "
            f"[{min(p_ratios):.4f}, {max(p_ratios):.4f}] {cr_med:12.4f} {rss_mib:9.1f}"
        )
    # Additivity check
    pred = ratios_out["elim"][1] * ratios_out["spell"][1] * ratios_out["settle1t"][1]
    actual = ratios_out["compose"][1]
    print(f"  Additivity: elim*spell*settle1t = {pred:.4f} vs actual compose = {actual:.4f} (diff {actual - pred:+.4f})")
    return ratios_out


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    build_bins()
    wikidata_1x = ROOT / "corpora" / "wikidata.bz2"
    wikidata_x4 = ROOT / "corpora" / "wikidata_x4.bz2"
    text_x4 = ROOT / "corpora" / "text_x4.bz2"

    cells = [
        ("wikidata_1t", "mibz2", 1, wikidata_1x, 7),
        ("wikidata_x4_4t_stream", "mibz2", 4, wikidata_x4, 7),
        ("wikidata_x4_4t_whole", "mibz2-whole", 4, wikidata_x4, 7),
        ("text_x4_1t", "mibz2", 1, text_x4, 7),
        ("text_x4_4t_whole", "mibz2-whole", 4, text_x4, 7),
    ]
    summary = {}
    for bname, _ in BUILDS:
        summary[bname] = {}
        for cname, mode, threads, corpus, rounds in cells:
            jpath = run_cell(bname, cname, mode, threads, corpus, rounds)
            summary[bname][cname] = summarize(bname, cname, jpath)
    (OUT_DIR / "summary.json").write_text(json.dumps(summary, indent=2))
    print("\nDONE! Saved summary to", OUT_DIR / "summary.json", flush=True)


if __name__ == "__main__":
    main()
