#!/usr/bin/env python3
"""Summarise per-block distributions from data/wikidata_blocks.jsonl."""

import json
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any


def quantiles(vals: list[float]) -> tuple[float, float, float, float, float]:
    """Return (min, p10, median, p90, max) of a non-empty list of floats."""
    s = sorted(vals)
    n = len(s)

    def q(p: float) -> float:
        idx = min(n - 1, max(0, round(p * (n - 1))))
        return s[idx]

    return q(0.0), q(0.10), q(0.50), q(0.90), q(1.0)


def main() -> None:
    """Print per-block quantile summary table for wikidata_blocks.jsonl."""
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("data/wikidata_blocks.jsonl")
    rows: list[dict[str, Any]] = [
        json.loads(line) for line in path.read_text().splitlines() if line.strip()
    ]
    print(f"Blocks: {len(rows)}")
    metrics: list[tuple[str, Callable[[dict[str, Any]], float]]] = [
        ("S/r", lambda d: d["cuts"] / d["r"]),
        ("phases/S", lambda d: d["phases"] / d["cuts"]),
        ("ties/S", lambda d: d["ties"] / d["cuts"]),
        ("b1_hops/strict_phase", lambda d: d["b1_hops"] / max(1, d["strict_phases"])),
        ("b1_max_hops", lambda d: float(d["b1_max_hops"])),
        ("b2_bitset/S", lambda d: d["b2_bitset"] / d["cuts"]),
        ("b2_splits/r", lambda d: d["b2_splits"] / d["r"]),
        ("b2_rules/r", lambda d: d["b2_rules"] / d["r"]),
        ("b2_cmds/r", lambda d: d["b2_cmds"] / d["r"]),
        ("c32_stop_scans/strict_phase", lambda d: d["c32_stop_scans"] / max(1, d["strict_phases"])),
    ]
    print(f"{'metric':<28} {'min':>9} {'p10':>9} {'median':>9} {'p90':>9} {'max':>9}")
    for name, fn in metrics:
        mn, p10, md, p90, mx = quantiles([fn(d) for d in rows])
        print(f"{name:<28} {mn:9.3f} {p10:9.3f} {md:9.3f} {p90:9.3f} {mx:9.3f}")


if __name__ == "__main__":
    main()
