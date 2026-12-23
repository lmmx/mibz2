#!/usr/bin/env python3
"""Measure 5 interleaved repeats of default (S), mtf-fold (FS), and split-flatq (S)
across all 233 Open Wikidata blocks (exact SHA-256 verified) using examples/mtf_fold."""
from __future__ import annotations

import json
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CORPUS = str(ROOT / "corpora" / "wikidata.bz2")

EXES = [
    ("default_S", "/tmp/backward-obs-target/release/examples/mtf_fold", "S"),
    ("mtf_fold_FS", "/tmp/backward-obs-target/release/examples/mtf_fold", "FS"),
    ("split_flatq_S", "/tmp/backward-obs-target-sf/release/examples/mtf_fold", "S"),
    ("split_flatq_FS", "/tmp/backward-obs-target-sf/release/examples/mtf_fold", "FS"),
]


def run_one(exe: str, arm: str) -> dict:
    out = subprocess.check_output(
        [exe, "--one", CORPUS, "--arm", arm, "--workers", "1", "--trace", "--prespin-ms", "0"],
        cwd=ROOT,
        text=True,
    )
    d = json.loads(out)
    assert d["check_pass"]["identical"], f"SHA mismatch on {exe} {arm}!"
    ts = d["trace_summary"]
    a5 = ts["a5_ns_per_w"] / 1e6
    a6a = ts["a6a_ns_per_w"] / 1e6
    fused = ts["fused_a5_a6a_ns_total"] / 1e6
    a6b = ts.get("a6b_ns_per_w", 0.0) / 1e6
    a6c = ts.get("a6c_ns_per_w", 0.0) / 1e6
    a7 = ts.get("a7_ns_per_w", 0.0) / 1e6
    return {
        "wall": d["wall_s"] * 1000.0,
        "wkr_cpu": ts["worker_cpu_ns_per_w"] / 1e6,
        "a5": a5,
        "a6a": a6a,
        "fused": fused,
        "tot_a5_6a": a5 + a6a + fused,
        "a6b": a6b,
        "a6c": a6c,
        "a7": a7,
        "folded": d["fold"]["folded"],
        "bailed": d["fold"]["bailed"],
    }


def main() -> None:
    active = [(lbl, exe, arm) for lbl, exe, arm in EXES if Path(exe).is_file()]
    if not active:
        sys.exit("No binaries found")
    # Warmup
    for lbl, exe, arm in active:
        run_one(exe, arm)
    data: dict[str, list[dict]] = {lbl: [] for lbl, _, _ in active}
    for r in range(5):
        seq = active if r % 2 == 0 else list(reversed(active))
        for lbl, exe, arm in seq:
            x = run_one(exe, arm)
            data[lbl].append(x)
            print(
                f"rep={r} {lbl:<15s} wall={x['wall']:6.2f} wkr_cpu={x['wkr_cpu']:6.2f} "
                f"a5={x['a5']:5.2f} a6a={x['a6a']:5.2f} fused={x['fused']:6.2f} "
                f"A5+A6a={x['tot_a5_6a']:6.2f} fold={x['folded']}/{x['bailed']}"
            )
    print("\n=== MEDIANS (n=5 interleaved, exact SHA-256 3f075e30.. verified) ===")
    meds = {}
    for lbl, _, _ in active:
        rows = data[lbl]
        m = {k: statistics.median(x[k] for x in rows) for k in ("wall", "wkr_cpu", "a5", "a6a", "fused", "tot_a5_6a", "a6b", "a6c", "a7")}
        meds[lbl] = m
        print(
            f"  {lbl:<15s} wall={m['wall']:6.2f} wkr_cpu={m['wkr_cpu']:6.2f} "
            f"a5={m['a5']:5.2f} a6a={m['a6a']:5.2f} fused={m['fused']:6.2f} "
            f"A5+A6a={m['tot_a5_6a']:6.2f}"
        )
    base = meds["default_S"]
    print("\n=== RATIOS vs default_S ===")
    for lbl in meds:
        m = meds[lbl]
        print(
            f"  {lbl:<15s} wall={m['wall']/base['wall']:.4f}x  "
            f"wkr_cpu={m['wkr_cpu']/base['wkr_cpu']:.4f}x  "
            f"A5+A6a={m['tot_a5_6a']/base['tot_a5_6a']:.4f}x "
            f"({m['tot_a5_6a']-base['tot_a5_6a']:+.2f} ms VM)"
        )
    if "split_flatq_S" in meds and "mtf_fold_FS" in meds:
        sf = meds["split_flatq_S"]
        fs = meds["mtf_fold_FS"]
        print(
            f"\n  mtf_fold_FS / split_flatq_S: wall={fs['wall']/sf['wall']:.4f}x  "
            f"wkr_cpu={fs['wkr_cpu']/sf['wkr_cpu']:.4f}x  "
            f"A5+A6a={fs['tot_a5_6a']/sf['tot_a5_6a']:.4f}x "
            f"({fs['tot_a5_6a']-sf['tot_a5_6a']:+.2f} ms VM)"
        )


if __name__ == "__main__":
    main()
