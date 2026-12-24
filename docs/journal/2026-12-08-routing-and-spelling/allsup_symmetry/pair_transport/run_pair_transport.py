#!/usr/bin/env python3
"""Re-run the reconstructed initial reference on the six pinned columns."""

import csv, hashlib, io, pathlib, subprocess, sys, tempfile
from followup.run import BLOCKS

root = pathlib.Path(__file__).resolve().parent
src = pathlib.Path(sys.argv[1]).resolve()
output = (
    pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else pathlib.Path("pair-transport-results.csv")
)
rows = []
with tempfile.TemporaryDirectory() as tmp:
    exe = pathlib.Path(tmp) / "pair_transport"
    subprocess.run(
        ["g++", "-O3", "-std=c++17", str(root / "pair_transport.cpp"), "-o", str(exe)], check=True
    )
    subprocess.run([str(exe), "--self-test"], check=True)
    for name, mark, expected in BLOCKS:
        data = src / name
        if hashlib.sha256(data.read_bytes()).hexdigest() != expected:
            raise ValueError(f"Wrong SHA-256 for {name}")
        out = subprocess.check_output([str(exe), name, str(mark)], cwd=src, text=True)
        rows.extend(csv.DictReader(io.StringIO(out)))
with output.open("w", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=list(rows[0]))
    writer.writeheader()
    writer.writerows(rows)
