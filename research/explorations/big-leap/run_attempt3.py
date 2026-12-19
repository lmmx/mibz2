#!/usr/bin/env python3
"""Attempt 3 screen: branchless AVX2 wiring (big-leap-wire) + 10-lane chase (big-leap-chase10)
+ zero-copy calling-thread fused settle + full composition (big-leap-all).

Reuses `base` and `compose` binaries from Attempt 1 where available and builds:
  - wire        (big-leap-wire)
  - chase10     (big-leap-chase10)
  - settle1t_zc (big-leap-settle-1t with zero-copy direct-out when out.is_empty())
  - all         (big-leap-all = elim + spell + settle1t_zc + wire + chase10)

in both `default` and `jcc32` builds, verifies 100% hash parity on wikidata, wikidata_x4, and
text_x4, and computes paired medians across 9 interleaved rotated rounds.
"""

import json
import os
import shutil
import statistics
import subprocess
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT_DIR = Path(__file__).resolve().parent / "results" / "attempt3"
BIN_DIR = Path("/tmp/big-leap-bins/attempt3")
A1_BIN_DIR = Path("/tmp/big-leap-bins/attempt1")

ARMS = [
    ("base", None),
    ("wire", ["--features", "big-leap-wire"]),
    ("chase10", ["--features", "big-leap-chase10"]),
    ("settle1t_zc", ["--features", "big-leap-settle-1t"]),
    ("all", ["--features", "big-leap-all"]),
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
            if aname == "base" and (A1_BIN_DIR / bname / "ab-base").exists():
                if not dest.exists():
                    shutil.copy2(A1_BIN_DIR / bname / "ab-base", dest)
                continue
            if dest.exists() and os.environ.get("REBUILD") != "1":
                print(f"[skip] {bname}/{aname} exists", flush=True)
                continue
            cmd = ["cargo", "build", "--release", "--example", "ab"] + (feat_args or [])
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
    subprocess.run(cmd, cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    return out_jsonl


def summarize(bname: str, cell_name: str, jsonl_path: Path):
    rows = [json.loads(line) for line in jsonl_path.read_text().splitlines() if line.strip()]
    by_round = defaultdict(dict)
    hashes = set()
    for r in rows:
        if r.get("termination") != "success":
            raise RuntimeError(f"Non-success in {jsonl_path}: {r}")
        hashes.add(r["hash"])
        short = r["arm"].rsplit("ab-", 1)[-1]
        by_round[r["round"]][short] = r
    if len(hashes) != 1:
        raise RuntimeError(f"HASH MISMATCH in {jsonl_path}: {hashes}")
    rounds = sorted(by_round.keys())
    print(f"\n=== {bname} | {cell_name} (rounds={len(rounds)}, hash={next(iter(hashes))}) ===")
    print(f"{'arm':<12} {'med_ms':>9} {'vs_base':>9} {'min-max':>17} {'cpu_vs_base':>12} {'rss_MiB':>9}")
    out = {}
    for aname, _ in ARMS:
        walls = [by_round[rd][aname]["wall"] * 1000.0 for rd in rounds]
        p_ratios = [by_round[rd][aname]["wall"] / by_round[rd]["base"]["wall"] for rd in rounds]
        c_ratios = [by_round[rd][aname]["cpu"] / by_round[rd]["base"]["cpu"] for rd in rounds]
        rss_mib = statistics.median([by_round[rd][aname]["rss_kb"] / 1024.0 for rd in rounds])
        w_med = statistics.median(walls)
        pr_med = statistics.median(p_ratios)
        cr_med = statistics.median(c_ratios)
        out[aname] = (w_med, pr_med, min(p_ratios), max(p_ratios), cr_med, rss_mib)
        print(
            f"{aname:<12} {w_med:9.2f} {pr_med:9.4f} "
            f"[{min(p_ratios):.4f}, {max(p_ratios):.4f}] {cr_med:12.4f} {rss_mib:9.1f}"
        )
    return out


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    build_bins()
    wikidata_1x = ROOT / "corpora" / "wikidata.bz2"
    wikidata_x4 = ROOT / "corpora" / "wikidata_x4.bz2"
    text_x4 = ROOT / "corpora" / "text_x4.bz2"

    cells = [
        ("wikidata_1t", "mibz2", 1, wikidata_1x, 9),
        ("wikidata_1t_oneshot", "mibz2-oneshot", 1, wikidata_1x, 9),
        ("wikidata_x4_4t_stream", "mibz2", 4, wikidata_x4, 7),
        ("text_x4_1t", "mibz2", 1, text_x4, 7),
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
