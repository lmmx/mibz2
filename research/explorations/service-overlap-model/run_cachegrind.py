#!/usr/bin/env python3
"""Collect Valgrind Cachegrind simulator counters on compact representative corpora.

EXPLICIT LABELING: Every figure produced here is `SIMULATOR_CACHEGRIND` — a deterministic
single-core LRU cache simulation, NOT physical hardware PMU measurements, NOT wall time,
and NOT bandwidth/queueing latency. Never mix with PHYSICAL_I9 or VM_MEASURED timings.
"""
from __future__ import annotations

import json
import re
import subprocess
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PROBE = HERE / "vm_probe/target/release/vm_probe"
OUT_PATH = HERE / "results/cachegrind_simulator.json"

INPUTS = {
    "text-one-block": REPO / "research/composition-probes/one-worker-i9/i9/text-one-block.bz2",
    "records": REPO / "research/pooled-division/corpora/records.bz2",
    "random": REPO / "research/pooled-division/corpora/random.bz2",
    "runs": REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "pattern": REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
}

GEOMETRIES = {
    "i9_ll_20mib_20way": ["--I1=32768,8,64", "--D1=32768,8,64", "--LL=20971520,20,64"],
    "vm_approx_ll_32mib_16way": ["--I1=32768,8,64", "--D1=32768,8,64", "--LL=33554432,16,64"],
}


def _parse_cg_summary(cg_out: Path) -> dict[str, int]:
    events: list[str] = []
    totals: list[int] = []
    for line in cg_out.read_text().splitlines():
        if line.startswith("events:"):
            events = line.split(":", 1)[1].strip().split()
        elif line.startswith("summary:"):
            totals = [int(x) for x in line.split(":", 1)[1].strip().split()]
    return dict(zip(events, totals))


def _parse_top_functions(cg_out: Path) -> list[dict[str, Any]]:
    """Aggregate Ir/Dr/Dw/D1mr/D1mw/DLmr/DLmw directly by `fn=` from cachegrind.out."""
    events: list[str] = []
    by_fn: dict[str, list[int]] = {}
    cur_fn = "(unknown)"
    for line in cg_out.read_text().splitlines():
        if line.startswith("events:"):
            events = line.split(":", 1)[1].strip().split()
        elif line.startswith("fn="):
            cur_fn = line[3:].strip()
            if cur_fn not in by_fn:
                by_fn[cur_fn] = [0] * len(events)
        elif line and line[0].isdigit() and events:
            parts = line.split()
            if len(parts) == len(events) + 1:
                acc = by_fn.setdefault(cur_fn, [0] * len(events))
                for i in range(len(events)):
                    acc[i] += int(parts[i + 1])
    ev_idx = {e: i for i, e in enumerate(events)}
    rows = []
    for sym, vals in by_fn.items():
        get = lambda k: vals[ev_idx[k]] if k in ev_idx else 0
        rows.append({
            "symbol": sym,
            "Ir": get("Ir"),
            "Dr": get("Dr"),
            "Dw": get("Dw"),
            "D1mr": get("D1mr"),
            "D1mw": get("D1mw"),
            "DLmr": get("DLmr"),
            "DLmw": get("DLmw"),
        })
    rows.sort(key=lambda r: -r["Ir"])
    return rows[:12]


def main() -> None:
    results: dict[str, Any] = {
        "measurement_kind": "SIMULATOR_CACHEGRIND",
        "disclaimer": (
            "Deterministic single-core LRU cache simulation via Valgrind Cachegrind. "
            "Ignores hardware prefetchers, OoO/MLP overlap, MSHR queueing, shared-L3 ring "
            "contention, DRAM bandwidth saturation, and multi-core interference. "
            "Comparison against physical i9 PMU misses (#4269) is directional only."
        ),
        "physical_i9_ref_4269_x4": {
            "measurement_kind": "PHYSICAL_I9",
            "alone_llc_misses": 316246,
            "decode_beside_decode_llc_misses": 3842237,
            "note": "5-core x4 demand loads missing shared L3 (LONGEST_LAT_CACHE / MEM_LOAD_RETIRED.L3_MISS).",
        },
        "runs": {},
    }

    with tempfile.TemporaryDirectory() as td:
        tdir = Path(td)
        for gname, gflags in GEOMETRIES.items():
            results["runs"][gname] = {}
            for cname, cpath in INPUTS.items():
                cg_file = tdir / f"{gname}_{cname}.cg"
                print(f"cachegrind {gname} / {cname}...")
                subprocess.run(
                    [
                        "valgrind", "--tool=cachegrind", "-q",
                        "--cache-sim=yes",
                        *gflags,
                        f"--cachegrind-out-file={cg_file}",
                        str(PROBE), "bench", str(cpath), "one", "1", "1", "ends", "0",
                    ],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    check=True,
                )
                summary = _parse_cg_summary(cg_file)
                top = _parse_top_functions(cg_file)
                results["runs"][gname][cname] = {
                    "measurement_kind": "SIMULATOR_CACHEGRIND",
                    "summary": summary,
                    "top_functions": top[:8],
                }
                print(f"  Ir={summary.get('Ir',0):,} DLmr={summary.get('DLmr',0):,} DLmw={summary.get('DLmw',0):,}")

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(json.dumps(results, indent=2) + "\n")
    print(f"Wrote {OUT_PATH}")


if __name__ == "__main__":
    main()
