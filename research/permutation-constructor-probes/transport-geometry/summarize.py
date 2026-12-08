#!/usr/bin/env python3
"""Independent raw-TSV audit, summary verification, and SHA-256 manifest builder
for `research/permutation-constructor-probes/transport-geometry/data/`.
"""

from __future__ import annotations

import csv
import hashlib
import statistics
from collections import defaultdict
from pathlib import Path


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def audit_pair(data_dir: Path, prefix: str) -> None:
    rep_path = data_dir / f"{prefix}_repeats.tsv"
    sum_path = data_dir / f"{prefix}_summary.tsv"
    if not rep_path.exists() or not sum_path.exists():
        print(f"[SKIP] {prefix}: missing TSV pair")
        return

    grouped = defaultdict(list)
    with rep_path.open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            key = (row["corpus"], row["cache"], row["arm"])
            grouped[key].append(
                (
                    float(row["c_cpu_ms"]),
                    float(row["e_cpu_ms"]),
                    float(row["ce_cpu_ms"]),
                )
            )

    mismatches = 0
    checked = 0
    with sum_path.open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            key = (row["corpus"], row["cache"], row["arm"])
            vals = grouped[key]
            assert vals, f"missing repeats for {key}"
            c_med = statistics.median([v[0] for v in vals])
            e_med = statistics.median([v[1] for v in vals])
            ce_med = statistics.median([v[2] for v in vals])
            ce_min = min(v[2] for v in vals)
            ce_max = max(v[2] for v in vals)
            if (
                abs(c_med - float(row["c_med_ms"])) > 0.01
                or abs(e_med - float(row["e_med_ms"])) > 0.01
                or abs(ce_med - float(row["ce_med_ms"])) > 0.01
                or abs(ce_min - float(row["ce_min_ms"])) > 0.01
                or abs(ce_max - float(row["ce_max_ms"])) > 0.01
            ):
                mismatches += 1
                print(f"[MISMATCH] {prefix} {key}")
            checked += 1
    assert mismatches == 0, f"{prefix}: {mismatches} summary mismatches!"
    print(f"[PASS] {prefix}: {checked} summary rows independently verified against raw repeats")


def main() -> None:
    probe_dir = Path(__file__).resolve().parent
    data_dir = probe_dir / "data"

    for prefix in [
        "dev_v1_base",
        "dev_v2_base",
        "dev_v3_base",
        "confirm_baseline",
        "confirm_native",
        "guards_baseline",
        "guards_native",
    ]:
        audit_pair(data_dir, prefix)

    # Write deterministic SHA-256 manifest of all archived data files (excluding MANIFEST itself)
    files = sorted(
        p for p in data_dir.iterdir() if p.is_file() and p.name != "MANIFEST.sha256"
    )
    manifest = data_dir / "MANIFEST.sha256"
    with manifest.open("w") as f:
        for p in files:
            f.write(f"{sha256_file(p)}  {p.name}\n")
    print(f"[PASS] Wrote {manifest.name} ({len(files)} files)")


if __name__ == "__main__":
    main()
