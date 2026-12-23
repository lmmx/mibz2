"""Median THREAD_ANY / thread cycles per stage (td_l1a raw slot event over core-pass cycles).

Usage: python3 -I any_ratio.py RUN_DIR. A ratio near 1 means the SMT sibling was idle while
the stage ran, so a per-thread Top-Down slot count of 4 * THREAD_ANY is the right one.
"""

import json
import statistics
import sys
from pathlib import Path

CELLS = [
    "default-1t",
    "jcc32-1t",
    "default-10t_direct",
    "jcc32-10t_direct",
    "default-10t_stream",
    "jcc32-10t_stream",
]


def first_event_medians(path: Path) -> dict[tuple[str, str], float]:
    """Median over repetitions of each (role, stage)'s first event value (raw, unscaled)."""
    values: dict[tuple[str, str], list[float]] = {}
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        record = json.loads(line)
        for role, rv in record["perf"]["roles"].items():
            for stage, sv in rv["stages"].items():
                values.setdefault((role, stage), []).append(sv["pmus"]["cpu"]["v"][0])
    return {k: statistics.median(v) for k, v in values.items()}


def main() -> None:
    """Print THREAD_ANY / cycles for every stage above one million cycles, per cell."""
    d = Path(sys.argv[1]) / "stage_counters"
    for cell in CELLS:
        any_cycles = first_event_medians(d / f"{cell}-td_l1a.jsonl")
        cycles = first_event_medians(d / f"{cell}-core.jsonl")
        rows = [
            f"{k[0]}/{k[1]}={any_cycles[k] / cycles[k]:.3f}"
            for k in sorted(cycles)
            if cycles[k] > 1e6 and k in any_cycles
        ]
        print(cell, " ".join(rows))


if __name__ == "__main__":
    main()
