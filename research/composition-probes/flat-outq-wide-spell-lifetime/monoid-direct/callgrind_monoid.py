#!/usr/bin/env python3
"""Deterministic Callgrind (Ir, Dr, Dw, D1mr, D1mw, DLmr, DLmw, Bcm) on direct placement.

Uses a small real Wikidata slice (first 18 blocks of wikidata.bz2, ~10 MB output, or
text-x8.bz2) so Callgrind finishes cleanly in ~20-30s per arm inside MIBZ2_HEAVY_LOCK.
"""
from __future__ import annotations

import argparse
import re
import subprocess as sp
from pathlib import Path

from stage_monoid import DEST, ROOT

METRICS = ("Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm")


def parse_summary(path: Path) -> dict[str, int]:
    events: list[str] = []
    summary: list[int] = []
    for line in path.read_text().splitlines():
        if line.startswith("events:"):
            events = line.split(":", 1)[1].split()
        elif line.startswith("summary:"):
            summary = [int(x) for x in line.split(":", 1)[1].split()]
            break
    assert events and summary and len(events) == len(summary), path
    return dict(zip(events, summary))


def run_callgrind(arms: list[str], corpus: Path, route: str, out_tsv: Path) -> None:
    out_tsv.parent.mkdir(parents=True, exist_ok=True)
    cg_dir = DEST / "callgrind"
    cg_dir.mkdir(parents=True, exist_ok=True)
    results: dict[str, dict[str, int]] = {}
    for arm in arms:
        exe = DEST / arm / "probe"
        cg_out = cg_dir / f"{arm}.cg"
        if cg_out.exists():
            cg_out.unlink()
        cmd = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--branch-sim=yes",
            "--LL=2097152,16,64",
            f"--callgrind-out-file={cg_out}",
            str(exe),
            str(corpus),
            route,
            "time",
        ]
        res = sp.run(cmd, check=True, capture_output=True, text=True)
        line = res.stdout.strip()
        results[arm] = parse_summary(cg_out)
        print(f"CG\t{arm}\t{line}", flush=True)

    with out_tsv.open("w") as f:
        f.write("arm\t" + "\t".join(METRICS) + "\n")
        for arm in arms:
            vals = [str(results[arm].get(m, 0)) for m in METRICS]
            f.write(f"{arm}\t" + "\t".join(vals) + "\n")

    stock = results.get("stock")
    if stock:
        print("\nCallgrind vs stock:")
        print(f"{'Arm':12s} " + " ".join(f"{m:>10s}" for m in ("Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bcm")))
        for arm in arms:
            parts = []
            for m in ("Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bcm"):
                v = results[arm].get(m, 0)
                s = stock.get(m, 1)
                pct = (v / s - 1.0) * 100.0
                parts.append(f"{pct:+9.2f}%")
            print(f"{arm:12s} " + " ".join(parts))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--corpus", type=Path, required=True)
    ap.add_argument("--route", default="service")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("arms", nargs="+")
    args = ap.parse_args()
    run_callgrind(args.arms, args.corpus, args.route, args.out)
