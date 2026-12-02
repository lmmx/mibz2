#!/usr/bin/env python3
"""Cold audit of archived phase costs; no timing or source-data writes."""

import argparse
import csv
import hashlib
import json
import statistics
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
TRANSPORT = ROOT / "research/permutation-constructor-probes/transport-geometry/data"
ENDPOINT = ROOT / "research/permutation-constructor-probes/top3gram-flat-c32/data/v4"


def verify_manifest(directory):
    """Verify every archived blob named by a data manifest."""
    count = 0
    for line in (directory / "MANIFEST.sha256").read_text().splitlines():
        digest, filename = line.split(maxsplit=1)
        path = directory / filename
        assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, path
        count += 1
    return count


def rows(path):
    """Read archived tab-separated observations."""
    with path.open() as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def compare(candidate, control, field, total):
    """Phase-elimination arithmetic, conditional on other measured costs unchanged."""
    a = [float(r[field]) for r in candidate]
    b = [float(r[total]) for r in control]
    assert len(a) == len(b) == 7
    median_a, median_b = statistics.median(a), statistics.median(b)
    return {
        "phase_median_ms": median_a,
        "control_total_median_ms": median_b,
        "phase_over_control": median_a / median_b,
        "median_gap_ms": median_a - median_b,
        "min_phase_minus_max_control_ms": min(a) - max(b),
        "phase_min_ms": min(a),
        "phase_max_ms": max(a),
        "control_min_ms": min(b),
        "control_max_ms": max(b),
    }


def audit():
    """Recompute conditional phase comparisons from original observations."""
    result = {
        "manifest_files": {
            "transport": verify_manifest(TRANSPORT),
            "endpoint": verify_manifest(ENDPOINT),
        },
        "v6b_emission_floor": [],
        "band_construction_floor": [],
        "endpoint_propagation_floor": [],
        "input_rows": 0,
    }
    for build in ("baseline", "native"):
        data = rows(TRANSPORT / f"confirm_{build}_repeats.tsv")
        result["input_rows"] += len(data)
        for corpus, cache in sorted({(r["corpus"], r["cache"]) for r in data}):
            cell = [r for r in data if (r["corpus"], r["cache"]) == (corpus, cache)]
            control_name = (
                "ctrl_mibz2_open" if corpus == "wikidata_heldout" else "ctrl_mibz2_segmented"
            )
            control = [r for r in cell if r["arm"] == control_name]
            candidate = [r for r in cell if r["arm"] == "v6b_lf2_runopt_8lane"]
            row = {"build": build, "corpus": corpus, "cache": cache, "control": control_name}
            result["v6b_emission_floor"].append(
                {**row, **compare(candidate, control, "e_cpu_ms", "ce_cpu_ms")}
            )
            if corpus == "wikidata_heldout":
                band = [r for r in cell if r["arm"] == "v5_band_native_k8"]
                result["band_construction_floor"].append(
                    {**row, **compare(band, control, "c_cpu_ms", "ce_cpu_ms")}
                )
        data = rows(ENDPOINT / f"heldout_{build}_repeats.tsv")
        result["input_rows"] += len(data)
        for regime in sorted({r["regime"] for r in data}):
            cell = [r for r in data if r["regime"] == regime]
            candidate = [r for r in cell if r["arm"] == "v4d_endpoint_direct7"]
            control = [r for r in cell if r["arm"] == "ctrl_open_fwd_4lane"]
            result["endpoint_propagation_floor"].append(
                {
                    "build": build,
                    "regime": regime,
                    "validity": "UNRESOLVED"
                    if (build, regime) == ("baseline", "EVICT64")
                    else "VALID",
                    **compare(candidate, control, "prop_ms", "CE_ms"),
                }
            )
    return result


def main():
    """Generate or compare the deterministic audit summary."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = audit()
    rendered = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.check:
        assert (HERE / "summary.json").read_text() == rendered, "summary differs"
        print(
            f"Verified {sum(result['manifest_files'].values())} manifest files, "
            f"{result['input_rows']} archived rows, and 24 phase comparisons."
        )
    else:
        (HERE / "summary.json").write_text(rendered)


if __name__ == "__main__":
    main()
