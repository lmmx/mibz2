#!/usr/bin/env python3
"""Reproduce the untimed census in a fresh output directory; keep old receipts."""
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
INPUTS = [
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
    "research/pooled-division/corpora/random.bz2",
    "research/pooled-division/corpora/records.bz2",
]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    destination = Path(sys.argv[1])
    destination.mkdir(parents=True, exist_ok=False)
    manifest = HERE / "Cargo.toml"
    subprocess.run(["cargo", "build", "--release", "--locked", "--manifest-path", str(manifest)], cwd=ROOT, check=True)
    binary = HERE / "target/release/cells-selective-word-materialisation"
    source_files = [HERE / "src/main.rs", HERE / "src/selected.rs", HERE / "build.rs", manifest,
                    HERE / "Cargo.lock", ROOT / "examples/rauzy.rs"]
    metadata = {
        "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "rustc": subprocess.check_output(["rustc", "--version", "--verbose"], text=True),
        "rustflags": os.environ.get("RUSTFLAGS", ""),
        "binary_sha256": digest(binary),
        "sources_sha256": {str(p.relative_to(ROOT)): digest(p) for p in source_files},
        "inputs_sha256": {p: digest(ROOT / p) for p in INPUTS},
        "scope": "untimed exactness and source-level operation census; no hardware traffic claim",
    }
    (destination / "environment.json").write_text(json.dumps(metadata, indent=2) + "\n")
    for name, args in [("exactness.txt", []), ("corpus.tsv", INPUTS)]:
        with (destination / name).open("w") as output:
            subprocess.run([str(binary), *args], cwd=ROOT, stdout=output, check=True)
    totals = {}
    with (destination / "corpus.tsv").open() as source:
        for row in csv.DictReader(source, delimiter="\t"):
            key = Path(row["file"]).name
            summary = totals.setdefault(key, {"blocks": 0, "rows": 0, "small": 0, "long": 0,
                                               "removed_read_bytes": 0, "removed_write_bytes": 0})
            summary["blocks"] += 1
            for field in summary:
                if field != "blocks":
                    summary[field] += int(row[field])
            assert row["exact"] == "true"
    (destination / "summary.json").write_text(json.dumps(totals, indent=2) + "\n")


if __name__ == "__main__":
    main()
