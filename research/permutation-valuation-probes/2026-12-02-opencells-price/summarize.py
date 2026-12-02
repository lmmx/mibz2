#!/usr/bin/env python3
"""Reproducible summariser for the frozen 2026-12-02 OpenCells C0/E0/E/g pricing diagnostic."""

from __future__ import annotations

import csv
import hashlib
import json
import statistics
from collections import defaultdict
from pathlib import Path

DIR = Path(__file__).resolve().parent
DATA = DIR / "data"


def load_repeats(path: Path) -> dict[tuple[str, str], list[dict[str, float]]]:
    out: dict[tuple[str, str], list[dict[str, float]]] = defaultdict(list)
    with path.open(newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            out[(r["regime"], r["arm"])].append(
                {
                    "wall_ms": float(r["wall_ms"]),
                    "C_ms": float(r["C_ms"]),
                    "E_ms": float(r["E_ms"]),
                    "E_lanes_ms": float(r["E_lanes_ms"]),
                    "E_fallback_ms": float(r["E_fallback_ms"]),
                    "admitted": int(r["admitted"]),
                    "refused": int(r["refused"]),
                    "walk_lanes": int(r["walk_lanes"]),
                    "walk_fallback": int(r["walk_fallback"]),
                    "persistent_B": int(r["persistent_B"]),
                    "peak_scratch_B": int(r["peak_scratch_B"]),
                }
            )
    return out


def stats(vals: list[float]) -> dict[str, float]:
    mn, mx = min(vals), max(vals)
    return {
        "med": round(statistics.median(vals), 3),
        "min": round(mn, 3),
        "max": round(mx, 3),
        "spread": round(mx / mn, 4),
    }


def main() -> int:
    cells = {}
    for build in ("baseline", "native"):
        inst = load_repeats(DATA / f"{build}_inst_repeats.tsv")
        uninst = load_repeats(DATA / f"{build}_uninst_repeats.tsv")
        for regime in ("WARM", "EVICT64"):
            ps_inst = inst[(regime, "prod_stream_open")]
            pb_inst = inst[(regime, "prod_block_open")]
            ps_un = uninst[(regime, "prod_stream_open")]
            pb_un = uninst[(regime, "prod_block_open")]
            pre = inst[(regime, "prebuilt_top3gram_flat_c32_1lane")]
            onl = inst[(regime, "online_top3gram_flat_c32_v2")]

            for row in ps_inst + pb_inst:
                assert row["admitted"] == 116 and row["refused"] == 0
                assert row["walk_lanes"] == 116 and row["walk_fallback"] == 0

            t_un = stats([x["wall_ms"] for x in ps_un])
            t_in = stats([x["wall_ms"] for x in ps_inst])
            b_un = stats([x["wall_ms"] for x in pb_un])
            b_in = stats([x["wall_ms"] for x in pb_inst])
            c0_blk = stats([x["C_ms"] for x in pb_inst])
            e0_blk = stats([x["E_ms"] for x in pb_inst])
            c0_str = stats([x["C_ms"] for x in ps_inst])
            e0_str = stats([x["E_ms"] for x in ps_inst])
            e_pre = stats([x["E_ms"] for x in pre])
            c_onl = stats([x["C_ms"] for x in onl])
            e_onl = stats([x["E_ms"] for x in onl])
            ce_onl = stats([x["wall_ms"] for x in onl])

            g_2pct = round(0.02 * t_un["med"], 3)
            g_5pct = round(0.05 * t_un["med"], 3)
            cmax_stream_e = round(c0_blk["med"] + e0_blk["med"] - e_pre["med"] - g_2pct, 3)
            cmax_hot_e = round(c0_blk["med"] + e0_blk["med"] - e_onl["med"] - g_2pct, 3)
            cmax_stream_e_5pct = round(c0_blk["med"] + e0_blk["med"] - e_pre["med"] - g_5pct, 3)

            valid = (
                t_in["spread"] <= 1.25
                and b_in["spread"] <= 1.25
                and t_un["spread"] <= 1.25
                and b_un["spread"] <= 1.25
            )
            cells[f"{build}_{regime.lower()}"] = {
                "valid": valid,
                "T_total_uninst": t_un,
                "T_total_inst": t_in,
                "stream_inst_overhead_pct": round((t_in["med"] / t_un["med"] - 1.0) * 100.0, 2),
                "block_wall_uninst": b_un,
                "block_wall_inst": b_in,
                "block_inst_overhead_pct": round((b_in["med"] / b_un["med"] - 1.0) * 100.0, 2),
                "C0_block": c0_blk,
                "E0_block": e0_blk,
                "C0_stream": c0_str,
                "E0_stream": e0_str,
                "E_prebuilt_streaming": e_pre,
                "online_v2_C": c_onl,
                "online_v2_E_hot": e_onl,
                "online_v2_CE": ce_onl,
                "persistent_bytes": pre[0]["persistent_B"],
                "peak_scratch_bytes": max(x["peak_scratch_B"] for x in onl),
                "g_2pct_ms": g_2pct,
                "g_5pct_ms": g_5pct,
                "Cmax_streaming_E_g2pct_ms": cmax_stream_e,
                "Cmax_hot_E_g2pct_ms": cmax_hot_e,
                "Cmax_streaming_E_g5pct_ms": cmax_stream_e_5pct,
                "online_v2_gap_vs_Cmax_hot_ms": round(c_onl["med"] - cmax_hot_e, 3),
                "online_v2_speedup_needed_x": round(c_onl["med"] / cmax_hot_e, 3),
            }

    out = {
        "baseline_sha": "edadb7ed898569fe1a6450864fa96a06fa1a3696",
        "performance_input_fingerprint": "a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e",
        "protocol_commit": "ab41933297ad0ace514f1dc095e6ca3b78a1a927",
        "corpus_sha256": "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
        "heldout_blocks": 116,
        "heldout_bytes": 104398845,
        "reviewed": False,
        "cells": cells,
    }
    (DATA / "summary.json").write_text(json.dumps(out, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    # Write MANIFEST.sha256 for all protocol, source, and data files
    manifest_files = [
        "protocol.md",
        "Cargo.toml",
        "src/main.rs",
        "summarize.py",
        *[f"data/{p.name}" for p in sorted(DATA.iterdir()) if p.name != "MANIFEST.sha256"],
    ]
    lines = []
    for rel in manifest_files:
        p = DIR / rel
        if p.is_file():
            digest = hashlib.sha256(p.read_bytes()).hexdigest()
            lines.append(f"{digest}  {rel}")
    (DATA / "MANIFEST.sha256").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
