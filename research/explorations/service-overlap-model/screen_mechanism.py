#!/usr/bin/env python3
"""Paired A/B local VM + Cachegrind screen for PoolRead eager slab release & read_to_end pre-reservation.

Strictly separates:
  - VM_MEASURED: alternating base vs cand runs (9 rounds) pinned to 0,1 and 0,1,2,3
  - SIMULATOR_CACHEGRIND: deterministic cachegrind counts (--cache-sim=yes --LL=20971520,20,64)
"""
from __future__ import annotations

import json
import os
import re
import statistics
import subprocess
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE_BIN = Path("/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/92f1a3c5-0cc0-4879-be85-13126ab27144/scratch/vm_probe_base")
CAND_BIN = HERE / "vm_probe/target/release/vm_probe"
OUT_PATH = HERE / "results/v4_mechanism_screen.json"

FIXTURES = {
    "text-x8": REPO / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    "records": REPO / "research/pooled-division/corpora/records.bz2",
}


def run_one(binary: Path, bz2: Path, mode: str, threads: int, sink: str, pin: str) -> dict[str, Any]:
    env = os.environ.copy()
    env["PIN_CPUS"] = pin
    p = subprocess.run([str(binary), "bench", str(bz2), mode, str(threads), "3", sink], env=env, capture_output=True, text=True, check=True)
    rows = [json.loads(l) for l in p.stdout.splitlines() if l.strip().startswith("{")]
    # Take median of calls 1..2 (after 1 warmup)
    use = rows[1:] if len(rows) >= 2 else rows
    return {
        "wall_ms": statistics.median(float(r["wall_ms"]) for r in use),
        "cpu_ms": statistics.median(float(r["cpu_ms"]) for r in use),
        "rss_kb": max(int(r.get("maxrss_kb", r.get("rss_kb", 0))) for r in use),
        "hash": use[0].get("hash"),
    }


def parse_cg_summary(cg_file: Path) -> dict[str, int]:
    events: list[str] = []
    summary: list[int] = []
    for line in cg_file.read_text().splitlines():
        if line.startswith("events: "):
            events = line.split()[1:]
        elif line.startswith("summary: "):
            summary = [int(x) for x in line.split()[1:]]
    return dict(zip(events, summary))


def run_cg(binary: Path, bz2: Path, mode: str, threads: int, sink: str) -> dict[str, int]:
    with tempfile.NamedTemporaryFile(suffix=".cg", delete=False) as tf:
        cg_path = Path(tf.name)
    try:
        subprocess.run(
            [
                "valgrind", "--tool=cachegrind", "--cache-sim=yes",
                "--LL=20971520,20,64", f"--cachegrind-out-file={cg_path}",
                str(binary), "bench", str(bz2), mode, str(threads), "2", sink,
            ],
            capture_output=True, text=True, check=True,
        )
        return parse_cg_summary(cg_path)
    finally:
        if cg_path.exists():
            cg_path.unlink()


def main() -> None:
    cells = [
        ("text-x8", "inmem_read", 2, "hash", "0,1"),
        ("text-x8", "inmem_read", 2, "ends", "0,1"),
        ("text-x8", "inmem_read", 4, "hash", "0,1,2,3"),
        ("text-x8", "inmem_lent", 2, "hash", "0,1"),
        ("records", "inmem_read", 2, "hash", "0,1"),
    ]
    rounds = 9
    vm_results: dict[str, Any] = {}
    for corp, mode, t, sink, pin in cells:
        bz2 = FIXTURES[corp]
        w_ratios, c_ratios = [], []
        b_walls, c_walls, b_cpus, c_cpus = [], [], [], []
        hashes_ok = True
        for r in range(rounds):
            if r % 2 == 0:
                rb = run_one(BASE_BIN, bz2, mode, t, sink, pin)
                rc = run_one(CAND_BIN, bz2, mode, t, sink, pin)
            else:
                rc = run_one(CAND_BIN, bz2, mode, t, sink, pin)
                rb = run_one(BASE_BIN, bz2, mode, t, sink, pin)
            if rb["hash"] != rc["hash"]:
                hashes_ok = False
            b_walls.append(rb["wall_ms"])
            c_walls.append(rc["wall_ms"])
            b_cpus.append(rb["cpu_ms"])
            c_cpus.append(rc["cpu_ms"])
            w_ratios.append(rc["wall_ms"] / rb["wall_ms"])
            c_ratios.append(rc["cpu_ms"] / rb["cpu_ms"])
        key = f"{corp}_{mode}_{t}t_{sink}"
        vm_results[key] = {
            "rounds": rounds,
            "hashes_exact": hashes_ok,
            "base_wall_median_ms": round(statistics.median(b_walls), 3),
            "cand_wall_median_ms": round(statistics.median(c_walls), 3),
            "wall_ratio_median": round(statistics.median(w_ratios), 4),
            "base_cpu_median_ms": round(statistics.median(b_cpus), 3),
            "cand_cpu_median_ms": round(statistics.median(c_cpus), 3),
            "cpu_ratio_median": round(statistics.median(c_ratios), 4),
        }
        print(f"VM  {key:26s}: wall {vm_results[key]['base_wall_median_ms']:6.2f} -> {vm_results[key]['cand_wall_median_ms']:6.2f} (ratio {vm_results[key]['wall_ratio_median']:.4f})  cpu ratio {vm_results[key]['cpu_ratio_median']:.4f}  hash_ok={hashes_ok}")

    # Deterministic Cachegrind counts on text-x8 inmem_read 2T hash
    cg_base = run_cg(BASE_BIN, FIXTURES["text-x8"], "inmem_read", 2, "hash")
    cg_cand = run_cg(CAND_BIN, FIXTURES["text-x8"], "inmem_read", 2, "hash")
    cg_diff = {
        k: {
            "base": cg_base.get(k, 0),
            "cand": cg_cand.get(k, 0),
            "ratio": round(cg_cand.get(k, 0) / max(1, cg_base.get(k, 0)), 5),
        }
        for k in ("Ir", "Dr", "Dw", "DLmr", "DLmw")
    }
    print("CG  text-x8_inmem_read_2t_hash:", cg_diff)

    out = {
        "schema": 1,
        "mechanism": "PoolRead eager recycle_cur + bounded read_to_end try_reserve (0 new unsafe, par_fused forbids unsafe)",
        "vm_measurement_kind": "VM_MEASURED",
        "vm_host": "4-vCPU Intel Xeon KVM devbox (alternating paired rounds)",
        "vm_cells": vm_results,
        "cachegrind_measurement_kind": "SIMULATOR_CACHEGRIND",
        "cachegrind_note": "Deterministic Valgrind Cachegrind (--cache-sim=yes --LL=20971520,20,64); NOT wall time.",
        "cachegrind_text_x8_inmem_read_2t_hash": cg_diff,
        "i9_queue_status": "NOT queued (no i9 run without independent review)",
    }
    OUT_PATH.write_text(json.dumps(out, indent=2) + "\n")
    print(f"Wrote {OUT_PATH}")


if __name__ == "__main__":
    main()
