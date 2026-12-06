#!/usr/bin/env python3
"""Independent raw-TSV summarizer and SHA-256 manifest builder for move-band-squaring."""

import csv
import hashlib
import statistics
import sys
from collections import defaultdict
from pathlib import Path


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def summarize_tsv(tsv_path: Path) -> list[dict]:
    groups: dict[tuple[str, str, str], list[dict]] = defaultdict(list)
    with tsv_path.open("r", newline="") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            key = (row["corpus"], row["cache"], row["arm"])
            groups[key].append(row)

    # Group by (corpus, cache) to compute ratios against ctrl_mibz2_open.
    by_cell: dict[tuple[str, str], dict[str, list[dict]]] = defaultdict(dict)
    for (corpus, cache, arm), rows in groups.items():
        by_cell[(corpus, cache)][arm] = rows

    out_rows = []
    for (corpus, cache), arm_map in sorted(by_cell.items()):
        ctrl_arm = "ctrl_mibz2_open" if "ctrl_mibz2_open" in arm_map else next(iter(arm_map))
        ctrl_ces = [float(r["ce_cpu_ms"]) for r in arm_map[ctrl_arm]]
        ctrl_med = statistics.median(ctrl_ces)
        ctrl_min, ctrl_max = min(ctrl_ces), max(ctrl_ces)
        ctrl_spread = ctrl_max / ctrl_min if ctrl_min > 0 else float("inf")
        valid = "VALID" if ctrl_spread <= 1.25 else "VOID"

        for arm, rows in sorted(arm_map.items()):
            cs = [float(r["c_cpu_ms"]) for r in rows]
            es = [float(r["e_cpu_ms"]) for r in rows]
            ces = [float(r["ce_cpu_ms"]) for r in rows]
            walls = [float(r["ce_wall_ms"]) for r in rows]
            pers = int(rows[0]["persist_bytes"])
            peak = int(rows[0]["peak_scratch_bytes"])
            ce_med = statistics.median(ces)
            ce_min, ce_max = min(ces), max(ces)
            if arm == ctrl_arm:
                zo = "CTRL"
            elif ce_max < ctrl_min:
                zo = "FAST"
            elif ce_min > ctrl_max:
                zo = "SLOW"
            else:
                zo = "OVLP"
            out_rows.append(
                {
                    "corpus": corpus,
                    "cache": cache,
                    "arm": arm,
                    "n": len(rows),
                    "c_med_ms": f"{statistics.median(cs):.3f}",
                    "e_med_ms": f"{statistics.median(es):.3f}",
                    "ce_med_ms": f"{ce_med:.3f}",
                    "ce_min_ms": f"{ce_min:.3f}",
                    "ce_max_ms": f"{ce_max:.3f}",
                    "wall_med_ms": f"{statistics.median(walls):.3f}",
                    "ce_vs_open": f"{(ce_med / ctrl_med if ctrl_med > 0 else 0.0):.4f}",
                    "zo": zo,
                    "ctrl_spread": f"{ctrl_spread:.3f}",
                    "valid": valid,
                    "persist_mb": f"{pers / 1e6:.3f}",
                    "peak_mib": f"{peak / (1024 * 1024):.3f}",
                }
            )
    return out_rows


def build_manifest(data_dir: Path) -> None:
    files = sorted(
        p for p in data_dir.iterdir() if p.is_file() and p.name != "MANIFEST.sha256"
    )
    lines = [f"{sha256_file(p)}  {p.name}" for p in files]
    (data_dir / "MANIFEST.sha256").write_text("\n".join(lines) + "\n")
    print(f"wrote {data_dir / 'MANIFEST.sha256'} ({len(lines)} files)")


def verify_manifest(data_dir: Path) -> None:
    manifest = data_dir / "MANIFEST.sha256"
    mismatches = 0
    count = 0
    for line in manifest.read_text().splitlines():
        if not line.strip():
            continue
        want, name = line.split("  ", 1)
        got = sha256_file(data_dir / name)
        count += 1
        if got != want:
            print(f"MISMATCH {name}: want {want}, got {got}", file=sys.stderr)
            mismatches += 1
    if mismatches:
        sys.exit(f"manifest verification FAILED ({mismatches}/{count} mismatches)")
    print(f"manifest OK ({count}/{count} files verified)")


def main() -> None:
    args = sys.argv[1:]
    if not args:
        sys.exit("usage: summarize.py [--tsv FILE | --manifest DIR | --verify DIR]")
    if args[0] == "--tsv":
        rows = summarize_tsv(Path(args[1]))
        if not rows:
            return
        fields = list(rows[0].keys())
        print("\t".join(fields))
        for r in rows:
            print("\t".join(str(r[k]) for k in fields))
    elif args[0] == "--manifest":
        build_manifest(Path(args[1]))
    elif args[0] == "--verify":
        verify_manifest(Path(args[1]))
    else:
        sys.exit(f"unknown arg: {args[0]}")


if __name__ == "__main__":
    main()
