"""Audit immutable summaries and exact consumers without collecting new timings."""

import csv
import hashlib
import io
import json
from pathlib import Path
import subprocess


ROOT = Path(__file__).resolve().parents[3]
SOURCE = "a8aa7bd326899ad5b83661fb1f6ec2e419d2a28f"
REGISTRATION = "62c5a35045e9591239f067a10e41928ec667efaf"
MERGED = "6c6cb151ab9874eb71934e934ed35100cfc4dc21"
PREFIX = "research/permutation-product-probes/return-bands-consumer-bench/"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def blob(path):
    return git("show", f"{SOURCE}:{PREFIX}{path}")


def rows(name):
    parsed = list(csv.DictReader(io.StringIO(blob(f"data/{name}.tsv").decode()), delimiter="\t"))
    assert len(parsed) == 15
    result = {r["arm"]: r for r in parsed}
    assert len(result) == len(parsed)
    for row in parsed:
        for key in row.keys() - {"arm", "build"}:
            row[key] = float(row[key]) if "." in row[key] else int(row[key])
        assert row["total_B"] == row["struct_B"] + row["dict_B"]
        assert row["wide_blks"] == 0
        for regime in ("warm", "cold"):
            assert row[f"{regime}_min_ms"] <= row[f"{regime}_med_ms"] <= row[f"{regime}_max_ms"]
    control = result["ctrl_open_fwd_4lane"]
    for row in parsed:
        for regime in ("warm", "cold"):
            ratio = row[f"{regime}_med_ms"] / control[f"{regime}_med_ms"]
            # TSV times are rounded to .01 ms and ratios to .0001.
            assert abs(ratio - row[f"{regime}_vs_ctrl4"]) < 0.0002
    return result


def qualify(row, control, threshold):
    return row["total_B"] <= control["total_B"] and all(
        row[f"{mode}_med_ms"] / control[f"{mode}_med_ms"] <= threshold
        and row[f"{mode}_max_ms"] < control[f"{mode}_min_ms"]
        for mode in ("warm", "cold")
    )


def summary_audit():
    subprocess.run(["git", "merge-base", "--is-ancestor", REGISTRATION, SOURCE], cwd=ROOT, check=True)
    subprocess.run(["git", "diff", "--quiet", SOURCE, MERGED, "--", PREFIX], cwd=ROOT, check=True)
    reg = "registration.md"
    assert git("show", f"{REGISTRATION}:{PREFIX}{reg}") == blob(reg)
    expected_hashes = {
        "registration.md": "4cb9a016f8732fb8f2b5ef28bb1ee9ea315b54233bf88e2a3b79317a3429ab87",
        "src/main.rs": "339d114c047b044652541f1ac2641d4eed764a744d5ae50111977b716d12193e",
        "data/baseline.tsv": "ff0eefd66a830a87f5ee421603e512b15082ee9f8af15dba9298320a3b6728a7",
        "data/native.tsv": "2736000543604aac3e0c279cb5bfc0d4c6dfaee4a391d012962ace132cede599",
        "data/baseline_run1_void_contended.tsv": "258556e36b9ac0edfb444e3e0b19813b4b59178f197e164ac68cd7a3305fb641",
        "data/baseline.log": "f50cbcced8e537bc4d3ed33994bec561541d9bf9d3bff45e6a0a2529235a7348",
        "data/native.log": "39d51c4cd0d203fe838598dbf872fc3dfc73883b5fdad84ced4648fae13804b1",
        "data/baseline_run1_void_contended.log": "cb52e4ef868b76d84b61f0c4ca507c01fe692a3013c34440a8f3331e656fbc10",
    }
    for path, expected in expected_hashes.items():
        assert hashlib.sha256(blob(path)).hexdigest() == expected, path
    result = {"implementation": SOURCE, "registration": REGISTRATION, "hashes": expected_hashes, "cells": {}}
    structures = None
    for build in ("baseline", "native", "baseline_run1_void_contended"):
        arms = rows(build)
        control = arms["ctrl_open_fwd_4lane"]
        spreads = {mode: control[f"{mode}_max_ms"] / control[f"{mode}_min_ms"] for mode in ("warm", "cold")}
        valid = all(value <= 1.25 for value in spreads.values())
        assert valid == (build != "baseline_run1_void_contended")
        log = blob(f"data/{build}.log").decode()
        assert "synthetic exactness: 240/240 PASS" in log
        assert "held-out exactness: 1740/1740 PASS" in log
        assert all(f"repeat {repeat}/7 done" in log for repeat in range(1, 8))
        stable = {name: {key: value for key, value in row.items() if key.endswith("_B") or key in ("visits", "bands_bal", "base_bands", "comps", "ff_max")} for name, row in arms.items()}
        if structures is None:
            structures = stable
        assert stable == structures
        cell = {"valid": valid, "control_spreads": spreads}
        if valid:
            q1 = [name for name in ("top_2gram_edge_4lane", "top_3gram_edge_4lane") if qualify(arms[name], control, 0.65)]
            q2 = [name for name, row in arms.items() if "band_" in name and row["ff_max"] <= 4 and qualify(row, control, 0.75)]
            assert q1 == ["top_3gram_edge_4lane"]
            assert q2 == ["top_3gram_band_1lane"]
            orig, rank = arms["top_2gram_band_1lane"], arms["top_2gram_rank_band_1lane"]
            assert orig["bands_bal"] == rank["bands_bal"] == 960384
            assert orig["base_bands"] == rank["base_bands"] == 799383
            assert rank["total_B"] - orig["total_B"] == 12 * rank["comps"] == 2676
            cell.update(q1=q1, q2=q2, rank_extra_bytes=2676)
            cell["targets"] = {name: {"warm_ms": row["warm_med_ms"], "cold_ms": row["cold_med_ms"], "bytes": row["total_B"], "visits": row["visits"], "offline_build_ms": row["build_ms"]} for name, row in arms.items() if name in ("ctrl_open_fwd_4lane", "top_3gram_edge_1lane", "top_3gram_edge_4lane", "top_3gram_band_1lane", "fbucket_top1_band_1lane")}
        result["cells"][build] = cell
    print(json.dumps(result, indent=2))



if __name__ == "__main__":
    summary_audit()
