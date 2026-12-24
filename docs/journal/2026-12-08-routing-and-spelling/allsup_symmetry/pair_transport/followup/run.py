#!/usr/bin/env python3
"""python3 run.py /path/to/admitted-bwt [output-directory]
No network needed. The data is on lmmx/mibz2 branch data/admitted-bwt.
Checks input SHA-256 against pinned hashes and runs the C++ differential tests.
"""

from pathlib import Path
import csv
import hashlib
import io
import subprocess
import sys
import tempfile

BLOCKS = [
    ("block-0.L", 264045, "db8764224ac4980112ddefbe85b8593f5236643fed71bf8f0b739567d4f2ac67"),
    ("block-2.L", 320807, "8b47073232d1d9cff7a0688399cfd405211045e15228706f213780e083fc4174"),
    ("block-85.L", 325088, "5def63ec66c914e1986a97f8206a8debd09f6e936f0bc8d8f4cab8544ff64fe8"),
    ("block-143.L", 802868, "eb443421d4d7b459a1db02a00c068f4c2f1e3b7e70f85674228ea2cba30ceba2"),
    ("block-210.L", 791429, "dd4d0c7d03dd6bc7ec8752ad03b2fd5607222c54bebab8d81ae98a2c277f3dcd"),
    ("block-207.L", 205180, "7343ef019b44f0e838e68abc09e36d9806a0f45249cf2286702a2e482e555099"),
]


def write_csv(path, rows):
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def main():
    source = Path(__file__).resolve().parent / "weave.cpp"
    directory = Path(sys.argv[1]).resolve()
    target = Path(sys.argv[2]) if len(sys.argv) > 2 else Path.cwd()
    target.mkdir(parents=True, exist_ok=True)
    rows = []
    sums = {}
    with tempfile.TemporaryDirectory() as scratch:
        exe = Path(scratch) / "weave"
        subprocess.run(["g++", "-std=c++17", "-O3", str(source), "-o", str(exe)], check=True)
        subprocess.run([str(exe), "--self-test"], check=True)
        for name, mark, expected in BLOCKS:
            data = directory / name
            if hashlib.sha256(data.read_bytes()).hexdigest() != expected:
                raise ValueError(f"Wrong SHA-256 for {name}")
            out = subprocess.check_output([str(exe), name, str(mark)], cwd=directory, text=True)
            print(name, "verified")
            for row in csv.DictReader(io.StringIO(out)):
                if row["period"] != row["n"]:
                    raise ValueError(f"Expected one cycle in {name}")
                rows.append(row)
                key = (row["depth"], "wide")
                totals = sums.setdefault(key, dict(depth=key[0], phase=key[1]))
                for field, value in row.items():
                    if field not in ("file", "depth", "phase", "period"):
                        if field == "longest":
                            totals[field] = max(totals.get(field, 0), int(value))
                        else:
                            totals[field] = totals.get(field, 0) + int(value)
    write_csv(target / "blocks.csv", rows)
    write_csv(target / "pooled.csv", list(sums.values()))


if __name__ == "__main__":
    main()
