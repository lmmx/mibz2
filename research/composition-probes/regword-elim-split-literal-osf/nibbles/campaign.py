"""Run one fixed final cell, with separate exact checks and fresh paired children."""
import argparse
import csv
from pathlib import Path
import subprocess
import sys

from stage import P

CELLS = {"x4-10-direct": 7482, "hold-10-direct": 7483, "x4-10-api": 7484}


def run(args):
    chosen = args.winner
    spec = args.spec
    arms = ["stock", chosen]
    if spec == "x4-10-direct":
        arms += ["pq", "b3"]
    jobs = [(1, f"exact-{spec}", ["--exact"]), (8, spec, [])]
    tables = []
    budget = args.budget
    for n, name, options in jobs:
        path = args.destination / f"{name}.tsv"
        cmd = [sys.executable, str(P / "screen.py"), spec, *arms, "--rounds", str(n),
               "--seed", str(CELLS[spec]), "--budget", str(int(budget)), "--out", str(path), *options]
        if args.lock:
            cmd.extend(["--lock", args.lock])
        if args.until:
            cmd.extend(["--until", args.until])
        subprocess.run(cmd, check=True)
        with open(path) as file:
            rows = list(csv.DictReader(file, delimiter="\t"))
        assert len(rows) == n * len(arms)
        budget -= sum(int(r["cpu"]) for r in rows) * 1e-9
        assert budget > 0
        tables.append(rows)
    assert len({(r["length"], r["checksum"]) for rows in tables for r in rows}) == 1
    for arm in arms:
        assert len({r["sha256"] for rows in tables for r in rows if r["arm"] == arm}) == 1
    print(f"{args.budget - budget:.3f} CPU seconds including exact checks")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("spec", choices=list(CELLS))
    ap.add_argument("winner", choices=["nib", "pairs"])
    ap.add_argument("--destination", type=Path, required=True)
    ap.add_argument("--lock")
    ap.add_argument("--budget", type=int, required=True)
    ap.add_argument("--until")
    run(ap.parse_args())
