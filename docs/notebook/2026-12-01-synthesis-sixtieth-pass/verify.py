#!/usr/bin/env python3
"""Recompute conditional phase floors and representation trade-offs; no new timings."""

import argparse
import csv
import hashlib
import io
import json
import statistics
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
CONSTRUCTOR = "b7c881dc938752213c6699e140144d0560b7620a"
PRODUCT = "6c6cb151ab9874eb71934e934ed35100cfc4dc21"
CBASE = "research/permutation-constructor-probes/band-bipartite-f1a/"
PBASE = "research/permutation-product-probes/return-bands-consumer-bench/"
SOURCES = {
    "constructor_baseline": (
        CONSTRUCTOR,
        CBASE + "data/v8/baseline.txt",
        "68789ba33cdca65af048ed446ba66bbc9846e8ace00cdc032f3d88d84b79c695",
    ),
    "constructor_native": (
        CONSTRUCTOR,
        CBASE + "data/v8/native.txt",
        "18cca3d949b5b74ef40a3fc0ba1a1b35c712f3d555e992ac45c05660d5f2eb53",
    ),
    "constructor_phases": (
        CONSTRUCTOR,
        CBASE + "src/band_bipartite.rs",
        "2cfe1584a472ae53fd9e58ddc3b6a2c21438a3517fb4ecdf5277737d72c8398f",
    ),
    "constructor_runner": (
        CONSTRUCTOR,
        CBASE + "src/main.rs",
        "a15e00697ec1fa1c8479b152bfdf5884823ca8e1a0fd9e9f90c0fc95d86c5065",
    ),
    "product_baseline": (
        PRODUCT,
        PBASE + "data/baseline.tsv",
        "ff0eefd66a830a87f5ee421603e512b15082ee9f8af15dba9298320a3b6728a7",
    ),
    "product_native": (
        PRODUCT,
        PBASE + "data/native.tsv",
        "2736000543604aac3e0c279cb5bfc0d4c6dfaee4a391d012962ace132cede599",
    ),
    "product_runner": (
        PRODUCT,
        PBASE + "src/main.rs",
        "339d114c047b044652541f1ac2641d4eed764a744d5ae50111977b716d12193e",
    ),
}


def read_sources():
    """Read and authenticate immutable primary blobs."""
    contents = {}
    for name, (commit, path, digest) in SOURCES.items():
        raw = subprocess.check_output(["git", "show", f"{commit}:{path}"], cwd=ROOT)
        assert hashlib.sha256(raw).hexdigest() == digest, name
        contents[name] = raw.decode()
    return contents


def med(values):
    """Return a reproducibly rounded median."""
    return round(statistics.median(values), 6)


def verify():
    """Validate source records and derive the conditional accounting tables."""
    source = read_sources()
    floors = []
    raw_count = 0
    for build in ("baseline", "native"):
        cells = {}
        for row in csv.reader(source[f"constructor_{build}"].splitlines()):
            if not row or row[0] != "RAW":
                continue
            assert len(row) == 14, row[:5]
            raw_count += 1
            if "HELDOUT" not in row[1]:
                continue
            key = (row[2], row[3])
            repeat = int(row[4])
            rows = cells.setdefault(key, {})
            assert repeat not in rows
            rows[repeat] = [int(v) / 1e6 for v in row[5:]]
        assert len(cells) == 20
        assert all(set(rows) == set(range(7)) for rows in cells.values())
        for (mode, arm), rows in sorted(cells.items()):
            if not arm.startswith("v8_"):
                continue
            control = "ctrl_fwd_4lane" if arm.endswith("_4l") else "ctrl_fwd"
            controls = cells[mode, control]
            # Nonoverlapping fields 0..7 are a6a,a6b,sort,census,dict,rank,wire,emit.
            # Field 8 (qdec) is a subphase already charged in census; never add it.
            ce = [sum(rows[r][:8]) for r in range(7)]
            control_ce = [sum(controls[r][:8]) for r in range(7)]
            remainder = [sum(rows[r][:5]) + rows[r][7] for r in range(7)]
            gap = [remainder[r] - control_ce[r] for r in range(7)]
            floors.append(
                {
                    "build": build,
                    "mode": mode,
                    "arm": arm,
                    "control": control,
                    "ce_ms": med(ce),
                    "control_ce_ms": med(control_ce),
                    "zero_rank_wire_remainder_ms": med(remainder),
                    "paired_gap_ms": med(gap),
                    "paired_gap_min_ms": round(min(gap), 6),
                    "paired_gap_max_ms": round(max(gap), 6),
                    "positive_pairs": sum(x > 0 for x in gap),
                    "pairs": 7,
                }
            )
    assert raw_count == 580
    native = [x for x in floors if x["build"] == "native"]
    assert len(native) == 8 and sum(x["positive_pairs"] for x in native) == 56

    tradeoffs = []
    for build in ("baseline", "native"):
        rows = {
            r["arm"]: r
            for r in csv.DictReader(io.StringIO(source[f"product_{build}"]), delimiter="\t")
        }
        assert len(rows) == 15
        for row in rows.values():
            assert int(row["total_B"]) == int(row["struct_B"]) + int(row["dict_B"])
        for family in ("top_2gram", "top_3gram"):
            edge, band = (rows[f"{family}_{kind}_1lane"] for kind in ("edge", "band"))
            assert edge["visits"] == band["visits"]
            assert edge["dict_B"] == band["dict_B"]
            for mode in ("warm", "cold"):
                tradeoffs.append(
                    {
                        "build": build,
                        "mode": mode,
                        "family": family,
                        "edge_ms": float(edge[f"{mode}_med_ms"]),
                        "band_ms": float(band[f"{mode}_med_ms"]),
                        # Difference of published rounded medians, not paired inference.
                        "band_constructor_saving_needed_ms": round(
                            float(band[f"{mode}_med_ms"]) - float(edge[f"{mode}_med_ms"]), 2
                        ),
                        "band_minus_edge_bytes": int(band["total_B"]) - int(edge["total_B"]),
                        "visits": int(edge["visits"]),
                    }
                )
    return {
        "sources": {k: {"commit": v[0], "path": v[1], "sha256": v[2]} for k, v in SOURCES.items()},
        "constructor_raw_rows_checked": raw_count,
        "constructor_counterfactuals": floors,
        "consumer_summary_rows_checked": 30,
        "consumer_tradeoffs": tradeoffs,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    rendered = json.dumps(verify(), indent=2, sort_keys=True) + "\n"
    target = HERE / "summary.json"
    if args.check:
        assert target.read_text() == rendered, "summary.json differs"
        print(
            "PASS: 7 source digests; 580 phase rows; 30 consumer rows; 56/56 native residuals positive"
        )
    else:
        target.write_text(rendered)
        print(target)
