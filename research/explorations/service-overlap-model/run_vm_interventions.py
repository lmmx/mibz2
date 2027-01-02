#!/usr/bin/env python3
"""Run controlled VM interventions (H6) on the 4-core Xeon KVM devbox and score vs frozen_predictions.json.

All outputs are explicitly labeled `measurement_kind: VM_MEASURED` and separated from `PHYSICAL_I9`.
Every timed call verifies exact byte count and output SHA-256/FNV-1a hash via `vm_probe`.
"""
from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PROBE = HERE / "vm_probe/target/release/vm_probe"
FROZEN_PATH = HERE / "frozen_predictions.json"
OUT_PATH = HERE / "results/vm_evaluation.json"

CORPORA = {
    "text-x8": REPO / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    "random": REPO / "research/pooled-division/corpora/random.bz2",
    "runs": REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "pattern-gen": REPO / "research/composition-probes/one-worker-i9/i9/pattern-gen.bz2",
}


def _run_bench(corpus_path: Path, mode: str, threads: int, calls: int, sink: str, held_us: int, pin_cpus: str) -> dict[str, Any]:
    env = os.environ.copy()
    env["PIN_CPUS"] = pin_cpus
    p = subprocess.run(
        [str(PROBE), "bench", str(corpus_path), mode, str(threads), str(calls), sink, str(held_us)],
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    rows = [json.loads(l) for l in p.stdout.splitlines() if l.strip().startswith("{")]
    walls = [r["wall_ms"] for r in rows]
    cpus = [r["cpu_ms"] for r in rows]
    wm = statistics.median(walls)
    cm = statistics.median(cpus)
    return {
        "wall_ms": round(wm, 4),
        "cpu_ms": round(cm, 4),
        "wall_spread_pct": round(100.0 * (max(walls) - min(walls)) / wm, 2) if wm > 0 else 0.0,
        "cpu_spread_pct": round(100.0 * (max(cpus) - min(cpus)) / cm, 2) if cm > 0 else 0.0,
        "rss_kb": max(r["rss_kb"] for r in rows),
        "bytes": rows[0]["bytes"],
        "hash": rows[0]["hash"],
        "rounds": len(rows),
    }


def _with_neighbour(nb_args: list[str] | None, nb_cpus: str, fn):
    if nb_args is None:
        return fn()
    env = os.environ.copy()
    env["PIN_CPUS"] = nb_cpus
    proc = subprocess.Popen(
        [str(PROBE), *nb_args],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
    )
    try:
        # Wait for neighbour "ready" signal (bounded timeout)
        assert proc.stdout is not None
        line = proc.stdout.readline()
        if "ready" not in line:
            time.sleep(0.3)
        return fn()
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


def main() -> None:
    if not PROBE.exists():
        raise SystemExit(f"Missing probe binary: {PROBE}")
    frozen = json.loads(FROZEN_PATH.read_text())
    h6_preds = frozen["predictions"]["H6_vm_interventions"]
    calls = 5  # 5 timed rounds after 1 untimed warmup

    results: dict[str, Any] = {
        "measurement_kind": "VM_MEASURED",
        "host": "xeon-kvm-4vcpu-38.5MiB-L3",
        "disclaimer": (
            "Shared KVM virtual machine (4 vCPU, 38.5 MiB L3). Subject to hypervisor scheduling "
            "jitter and shared host DRAM traffic; NEVER mixed with PHYSICAL_I9 figures."
        ),
        "neighbours": {},
        "consumer": {},
        "concurrency": {},
    }

    # 1. Neighbour matrix on text-x8.bz2 (2 cores 0,1 vs neighbour on 2,3)
    tx8 = CORPORA["text-x8"]
    print("=== VM H6a: Neighbour matrix (text-x8.bz2, CPUs 0,1 vs 2,3) ===")
    for lbl, nb_args in [
        ("none", None),
        ("spin", ["spin", "2"]),
        ("hold_1", ["hold", "2", "1024"]),
        ("hold_8", ["hold", "2", "8192"]),
        ("hold_24", ["hold", "2", "24576"]),
        ("hold_48", ["hold", "2", "49152"]),
        ("move", ["move", "2"]),
        ("decode", ["decode_loop", str(tx8), "2"]),
    ]:
        meas = _with_neighbour(nb_args, "2,3", lambda: _run_bench(tx8, "inmem_lent", 2, calls, "ends", 0, "0,1"))
        pr = h6_preds["neighbours"][lbl]["overlap_aware"]
        results["neighbours"][lbl] = {
            "measured": meas,
            "pred_overlap_aware": {"wall_ms": pr["wall_ms"], "cpu_ms": pr["cpu_ms"]},
            "wall_err_pct": round(100.0 * (pr["wall_ms"] - meas["wall_ms"]) / meas["wall_ms"], 2),
            "cpu_err_pct": round(100.0 * (pr["cpu_ms"] - meas["cpu_ms"]) / meas["cpu_ms"], 2),
        }
        print(f"  {lbl:8s}: meas wall={meas['wall_ms']:7.2f}ms (spr {meas['wall_spread_pct']:4.1f}%) cpu={meas['cpu_ms']:7.2f}ms | pred_OA wall={pr['wall_ms']:7.2f}ms cpu={pr['cpu_ms']:7.2f}ms")

    # 2. Consumer residency matrix on text-x8.bz2
    print("\n=== VM H6b: Consumer residency matrix (text-x8.bz2, 2T on CPUs 0,1) ===")
    for contract in ("stream", "inmem_lent", "inmem_read"):
        for sink, held_us in (("ends", 0), ("hash", 0), ("slow_hash", 400)):
            key = f"{contract}_{sink}"
            meas = _run_bench(tx8, contract, 2, calls, sink, held_us, "0,1")
            pr = h6_preds["consumer"][key]["overlap_aware"]
            results["consumer"][key] = {
                "measured": meas,
                "pred_overlap_aware": {"wall_ms": pr["wall_ms"], "cpu_ms": pr["cpu_ms"]},
                "wall_err_pct": round(100.0 * (pr["wall_ms"] - meas["wall_ms"]) / meas["wall_ms"], 2),
                "cpu_err_pct": round(100.0 * (pr["cpu_ms"] - meas["cpu_ms"]) / meas["cpu_ms"], 2),
            }
            print(f"  {key:22s}: meas wall={meas['wall_ms']:7.2f}ms cpu={meas['cpu_ms']:7.2f}ms | pred_OA wall={pr['wall_ms']:7.2f}ms cpu={pr['cpu_ms']:7.2f}ms")

    # 3. Contract x concurrency matrix (text-x8, random, runs, pattern-gen @ 1..4T)
    print("\n=== VM H6c: Contract x concurrency matrix ===")
    conc_errs = {m: [] for m in ("additive", "occupancy_only", "ws_traffic", "overlap_aware")}
    for corp in ("text-x8", "random", "runs", "pattern-gen"):
        cpath = CORPORA[corp]
        for contract in ("stream", "whole", "inmem_lent", "inmem_read"):
            sk = "none" if contract == "whole" else "ends"
            for t in (1, 2, 3, 4):
                key = f"{corp}_{contract}_{t}t"
                pin = ",".join(str(i) for i in range(t))
                meas = _run_bench(cpath, contract, t, 4, sk, 0, pin)
                pm = h6_preds["concurrency"][key]
                err_map = {}
                for m in conc_errs:
                    e = 100.0 * (pm[m]["cpu_ms"] - meas["cpu_ms"]) / meas["cpu_ms"]
                    conc_errs[m].append(abs(e))
                    err_map[m] = round(e, 2)
                results["concurrency"][key] = {
                    "measured": meas,
                    "pred_cpu_ms": {m: pm[m]["cpu_ms"] for m in conc_errs},
                    "pred_wall_ms": {m: pm[m]["wall_ms"] for m in conc_errs},
                    "cpu_err_pct": err_map,
                }
        print(f"  done corpus={corp}")

    results["concurrency_cpu_mape_pct"] = {m: round(statistics.mean(v), 2) for m, v in conc_errs.items()}
    print("\nVM H6c CPU-time MAPE%:", results["concurrency_cpu_mape_pct"])
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(json.dumps(results, indent=2) + "\n")
    print(f"Wrote {OUT_PATH}")


if __name__ == "__main__":
    main()
