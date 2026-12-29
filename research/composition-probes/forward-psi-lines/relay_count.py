"""Export the separate per-tile sufficient statistics for the second geometry."""

import csv
from pathlib import Path
import subprocess as sp
import sys

from oracle import driver, historical, once
from study import TRAIN


def export(dest, kind, mode):
    """Add a mark-free structural log to the existing, untimed histogram pass."""
    historical(dest, "census", "clock")
    path = dest / "src/bwt.rs"
    old = "        extra += exits;"
    addition = """
        eprintln!("T {n} {} {primary} {start} {end} {real} {exits}",r.len());"""
    path.write_text(once(path.read_text(), old, old + addition))


def measure(root, out):
    """Never collect trial times. Check every delivered output with the original caller."""
    with (out / "tiles.tsv").open("x") as f:
        log = csv.writer(f, delimiter="\t", lineterminator="\n")
        log.writerow("input block rows records primary begin end lines quota".split())
        for name in TRAIN:
            ref = root / "data" / (name + ".out")
            run = sp.run(
                [root / "tiles", ref.with_suffix(".bz2"), "0", str(ref.stat().st_size), ref],
                capture_output=True,
                text=True,
                check=True,
            )
            i = 0
            for line in run.stderr.splitlines():
                cols = line.split()
                if cols[0] == "T":
                    log.writerow([name, i, *cols[1:]])
                elif cols[0] == "H":
                    i += 1
                else:
                    assert cols[0] == "B"
            print(name, i, "blocks")


if __name__ == "__main__":
    root = Path(sys.argv[1]).resolve()
    driver.edit = export
    driver.build(root, "tiles")
    measure(root, Path(sys.argv[2]))
