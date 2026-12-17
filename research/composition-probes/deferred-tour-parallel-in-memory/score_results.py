#!/usr/bin/env python3
"""Reproducible scorer for Investigation B raw TSVs."""
import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from run_study import geo_ci


def summarize(tsv_path: Path, ref_arm: str) -> None:
    rows = list(csv.DictReader(tsv_path.open(), delimiter="\t"))
    cells = defaultdict(lambda: defaultdict(dict))
    arms_order = []
    for r in rows:
        key = (r["corpus"], r["consume"], int(r["workers"]), int(r["threads"]))
        arm = r["arm"]
        if arm not in arms_order:
            arms_order.append(arm)
        cells[key][arm][int(r["round"])] = r
    for (corpus, consume, w, t), by_arm in cells.items():
        arms = [a for a in arms_order if a in by_arm]
        rounds = sorted(by_arm[ref_arm].keys())
        nbytes = int(by_arm[ref_arm][rounds[0]]["bytes"])
        hashes = {by_arm[a][k]["hash"] for a in arms for k in rounds}
        assert len(hashes) == 1, f"HASH MISMATCH {hashes}"
        print(
            f"\n=== {corpus} | {consume} | w={w} (t={t}) | {len(rounds)} rounds | {nbytes:,} B | hash={next(iter(hashes))} ==="
        )
        print(
            f"{'Arm':<10} {'Wall ms':>9} {'MB/s':>8} {'Wall/Ref [95% CI]':>24} {'Wins':>5} {'CPU ms':>9} {'CPU/Ref [95% CI]':>24} {'RSS MiB':>8} {'RSS/Ref':>8}"
        )
        for a in arms:
            rs = [by_arm[a][k] for k in rounds]
            mw = statistics.median(float(x["wall_ms"]) for x in rs)
            mc = statistics.median(float(x["cpu_ms"]) for x in rs)
            mr = statistics.median(float(x["rss_kb"]) for x in rs) / 1024.0
            mbps = (nbytes / (mw / 1e3)) / 1e6
            if a == ref_arm:
                print(
                    f"{a:<10} {mw:9.2f} {mbps:8.1f} {'1.0000 (ref)':>24} {'-':>5} {mc:9.2f} {'1.0000 (ref)':>24} {mr:8.2f} {'1.0000':>8}"
                )
            else:
                wr = [
                    float(by_arm[a][k]["wall_ms"]) / float(by_arm[ref_arm][k]["wall_ms"])
                    for k in rounds
                ]
                cr = [
                    float(by_arm[a][k]["cpu_ms"]) / float(by_arm[ref_arm][k]["cpu_ms"])
                    for k in rounds
                ]
                rr = [
                    float(by_arm[a][k]["rss_kb"]) / float(by_arm[ref_arm][k]["rss_kb"])
                    for k in rounds
                ]
                wg, wlo, whi = geo_ci(wr)
                cg, clo, chi = geo_ci(cr)
                rg, _, _ = geo_ci(rr)
                wins = sum(1 for x in wr if x < 1.0)
                print(
                    f"{a:<10} {mw:9.2f} {mbps:8.1f} {wg:.4f} [{wlo:.4f},{whi:.4f}] {wins:>2}/{len(rounds):<2} {mc:9.2f} {cg:.4f} [{clo:.4f},{chi:.4f}] {mr:8.2f} {rg:8.4f}"
                )


def main() -> None:
    rdir = Path(__file__).resolve().parent / "results"
    print("########## STAGE 1 SCREEN: WIKIDATA X1 (vs C0) ##########")
    summarize(rdir / "stage1_screen.tsv", "C0")
    print("\n########## STAGE 2 CONFIRM: WIKIDATA X4 LENT (vs literal v0.5.32) ##########")
    summarize(rdir / "stage2_confirm_x4_lent.tsv", "v0.5.32")
    print("\n########## STAGE 2 CONFIRM: WIKIDATA X4 READ (vs literal v0.5.32) ##########")
    summarize(rdir / "stage2_confirm_x4_read.tsv", "v0.5.32")
    print("\n########## STAGE 2 GUARDS (vs C0) ##########")
    summarize(rdir / "stage2_guards.tsv", "C0")


if __name__ == "__main__":
    main()
