#!/usr/bin/env python3
"""Controlled VM micro-probes validating the 6 separated v3 interface components.

Labels every record strictly `VM_MEASURED` (4-vCPU Intel Xeon KVM devbox).
Uses existing `vm_probe/target/release/vm_probe` binary on unmodified mibz2 0.5.43.
"""
from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PROBE = HERE / "vm_probe/target/release/vm_probe"
OUT_PATH = HERE / "results/v3_vm_interventions.json"

FIXTURES = {
    "text-x8": REPO / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    "records": REPO / "research/pooled-division/corpora/records.bz2",
    "random": REPO / "research/pooled-division/corpora/random.bz2",
}


def run_probe(bz2_path: Path, mode: str, threads: int, calls: int, sink: str, held_us: int = 0, pin_cpus: str = "") -> dict[str, Any]:
    env = os.environ.copy()
    if pin_cpus:
        env["PIN_CPUS"] = pin_cpus
    cmd = [str(PROBE), "bench", str(bz2_path), mode, str(threads), str(calls), sink]
    if held_us > 0:
        cmd.append(str(held_us))
    p = subprocess.run(cmd, env=env, capture_output=True, text=True, check=True)
    rows = [json.loads(line) for line in p.stdout.splitlines() if line.strip().startswith("{")]
    # Drop first warmup call if calls >= 3
    use = rows[1:] if len(rows) >= 3 else rows
    walls = [float(r["wall_ms"]) for r in use]
    cpus = [float(r["cpu_ms"]) for r in use]
    hashes = {r.get("hash") for r in use}
    return {
        "n_measured": len(use),
        "wall_median_ms": round(statistics.median(walls), 3),
        "wall_iqr_ms": round(statistics.quantiles(walls, n=4)[2] - statistics.quantiles(walls, n=4)[0], 3) if len(walls) >= 4 else 0.0,
        "cpu_median_ms": round(statistics.median(cpus), 3),
        "rss_kib": max(int(r.get("maxrss_kb", r.get("rss_kb", 0))) for r in use),
        "out_bytes": int(use[0].get("out_bytes", use[0].get("bytes", 0))),
        "hash_consistent": len(hashes) == 1,
    }


def main() -> None:
    if not PROBE.exists():
        print(f"MISSING vm_probe binary: {PROBE}", file=sys.stderr)
        sys.exit(1)
    for k, p in FIXTURES.items():
        if not p.exists():
            print(f"MISSING fixture {k}: {p}", file=sys.stderr)
            sys.exit(1)

    results: dict[str, Any] = {
        "schema": 3,
        "measurement_kind": "VM_MEASURED",
        "host_note": "4-vCPU Intel Xeon KVM devbox (shared host; report both CPU ms and wall ms honestly; L3-vs-DRAM separation is limited by KVM spread).",
        "consumer": {},
        "routes": {},
        "first_touch": {},
    }

    # 1. Consumer separation: ends vs hash vs slow_hash (400 us/blk) on text-x8 @ 2T pinned (0,1)
    tx8 = FIXTURES["text-x8"]
    for mode in ("stream", "inmem_lent", "inmem_read"):
        for sink, hus in (("ends", 0), ("hash", 0), ("slow_hash", 400)):
            key = f"{mode}_{sink}_2t_pin"
            results["consumer"][key] = run_probe(tx8, mode, 2, 5, sink, held_us=hus, pin_cpus="0,1")
            print(f"consumer {key:28s}: wall={results['consumer'][key]['wall_median_ms']:7.2f}  cpu={results['consumer'][key]['cpu_median_ms']:7.2f}")

    # 2. Route separation: text-x8 (seg_high_r/refused, 1.2x RLE1) vs records/random (seg_col, r/n~1.0)
    for name in ("text-x8", "records", "random"):
        fp = FIXTURES[name]
        for mode, t, pin in [("one", 1, "0"), ("inmem_lent", 1, "0"), ("inmem_lent", 2, "0,1"), ("inmem_lent", 4, "0,1,2,3"), ("inmem_read", 2, "0,1")]:
            sk = "none" if mode == "one" else "ends"
            key = f"{name}_{mode}_{t}t_pin"
            results["routes"][key] = run_probe(fp, mode, t, 5, sk, pin_cpus=pin)
            print(f"route    {key:28s}: wall={results['routes'][key]['wall_median_ms']:7.2f}  cpu={results['routes'][key]['cpu_median_ms']:7.2f}")

    # 3. First-touch separation: whole vs stream(ends) on text-x8 @ 2T pinned
    ft_whole = run_probe(tx8, "whole", 2, 5, "none", pin_cpus="0,1")
    ft_stream = results["consumer"]["stream_ends_2t_pin"]
    gb = ft_whole["out_bytes"] / 1e9
    results["first_touch"]["text-x8_whole_2t_pin"] = ft_whole
    results["first_touch"]["text-x8_stream_ends_2t_pin"] = ft_stream
    results["first_touch"]["delta_cpu_ms_per_gb"] = round((ft_whole["cpu_median_ms"] - ft_stream["cpu_median_ms"]) / max(1e-6, gb), 1)
    results["first_touch"]["delta_wall_ms"] = round(ft_whole["wall_median_ms"] - ft_stream["wall_median_ms"], 3)
    print(f"first_touch whole-stream_ends 2T: dcpu={results['first_touch']['delta_cpu_ms_per_gb']} ms/GB, dwall={results['first_touch']['delta_wall_ms']} ms")

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(json.dumps(results, indent=2) + "\n")
    print(f"Wrote {OUT_PATH}")


if __name__ == "__main__":
    main()
