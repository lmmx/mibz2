#!/usr/bin/env python3
"""Read immutable OpenCells pricing evidence without rewriting its manifest."""
import csv
import hashlib
import io
import json
import statistics
import subprocess

PIN = "eeb0fa4ee174026d8ac4f2f6546337d8380f9793"
PROTOCOL = "ab41933297ad0ace514f1dc095e6ca3b78a1a927"
BASE = "research/permutation-valuation-probes/2026-12-02-opencells-price/"


def blob(path, pin=PIN):
    return subprocess.check_output(["git", "show", f"{pin}:{BASE}{path}"])


def rows(name):
    data = list(csv.DictReader(io.StringIO(blob("data/" + name).decode()), delimiter="\t"))
    assert len(data) == 56
    keys = [(r["regime"], r["arm"], r["repeat"]) for r in data]
    assert len(set(keys)) == 56
    assert {int(r["repeat"]) for r in data} == set(range(7))
    return data


def values(data, regime, arm, field):
    return [float(r[field]) for r in data if r["regime"] == regime and r["arm"] == arm]


def spread(vals):
    return max(vals) / min(vals)


def main():
    manifest = blob("data/MANIFEST.sha256").decode().splitlines()
    for line in manifest:
        digest, name = line.split("  ")
        assert hashlib.sha256(blob(name)).hexdigest() == digest, name
    assert blob("protocol.md", PROTOCOL) == blob("protocol.md")
    summary = json.loads(blob("data/summary.json"))
    out = {"source": PIN, "manifest_files": len(manifest), "raw_rows": 448, "cells": {}}
    for build in ("baseline", "native"):
        for suffix in ("", "_run1"):
            inst = rows(f"{build}_inst{suffix}_repeats.tsv")
            uninst = rows(f"{build}_uninst{suffix}_repeats.tsv")
            for r in inst:
                if r["arm"].startswith("prod_"):
                    assert (int(r["admitted"]), int(r["refused"]), int(r["walk_lanes"]), int(r["walk_fallback"])) == (116, 0, 116, 0)
            for regime in ("WARM", "EVICT64"):
                def med(arm, field, data=inst):
                    return statistics.median(values(data, regime, arm, field))
                block = [r for r in inst if r["regime"] == regime and r["arm"] == "prod_block_open"]
                # Frozen protocol uses phase C+E, not the published summariser's outer wall.
                ce_spread = spread([float(r["C_ms"]) + float(r["E_ms"]) for r in block])
                stream_spread = spread(values(inst, regime, "prod_stream_open", "wall_ms"))
                c0 = med("prod_block_open", "C_ms")
                e0 = med("prod_block_open", "E_ms")
                pre = med("prebuilt_top3gram_flat_c32_1lane", "E_ms")
                g = 0.02 * med("prod_stream_open", "wall_ms", uninst)
                c = med("online_top3gram_flat_c32_v2", "C_ms")
                e = med("online_top3gram_flat_c32_v2", "E_ms")
                key = f"{build}_{regime.lower()}{suffix}"
                out["cells"][key] = {
                    "phase_spread": ce_spread,
                    "stream_spread": stream_spread,
                    "frozen_contention_valid": ce_spread <= 1.25 and stream_spread <= 1.25,
                    "C0_ms": c0, "E0_ms": e0, "E_pre_ms": pre, "g_ms": g,
                    "Cmax_ms": c0 + e0 - pre - g,
                    "C_online_ms": c, "E_online_ms": e,
                }
                if not suffix:
                    old = summary["cells"][f"{build}_{regime.lower()}"]
                    for field, val in [("C0_block", c0), ("E0_block", e0), ("E_prebuilt_streaming", pre), ("online_v2_C", c), ("online_v2_E_hot", e)]:
                        assert abs(old[field]["med"] - val) <= 0.00051, field
                    assert abs(old["Cmax_streaming_E_g2pct_ms"] - (c0 + e0 - pre - g)) <= 0.002
                    assert out["cells"][key]["frozen_contention_valid"]
    print(json.dumps(out, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
