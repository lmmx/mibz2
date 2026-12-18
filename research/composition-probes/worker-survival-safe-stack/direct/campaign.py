"""Frozen paid cells. Run in a fresh directory, with the shared VM lock."""
import argparse
import csv
from pathlib import Path
import statistics
import subprocess as sp
import sys

from geometry import HERE
from score import read
from fixtures import GUARDS


def select(file):
    [cell] = read(file).values()
    assert set(cell) == {f"{a}-base" for a in "SWABC"}
    assert all(len(rows) == 8 for rows in cell.values())
    best = min("ABC", key=lambda a: statistics.geometric_mean(
        r["cpu"] / cell["S-base"][turn]["cpu"]
        for turn, r in cell[f"{a}-base"].items()))
    return best


def measured(folder, mode, lock, which):
    def run(name, route, corpus, rounds, seed, arms, layout="base"):
        out = folder / (name + ".tsv")
        # Never replace an old or interrupted cell.
        if out.exists():
            raise FileExistsError(out)
        sp.run(["flock", lock, sys.executable, HERE / "measure.py", "--route", route,
                "--data", *corpus.split(), "--rounds", str(rounds),
                "--seed", str(seed), "--out", out,
                "--arms", *(f"{a}-{layout}" for a in arms)], check=True)
        with out.open() as f:
            rows = list(csv.DictReader(f, delimiter="\t"))
        assert len(rows) == rounds * len(arms) * len(corpus.split())
        print("cpu_s", name, sum(int(r["user_us"]) + int(r["sys_us"]) for r in rows) / 1e6,
              flush=True)

    if mode == "dev":
        run("dev", "direct", "train", 8, 163498, "SWABC")
        print("chosen", select(folder / "dev.tsv"))
        return
    challenger = select(folder / "dev.tsv")
    print("chosen", challenger, flush=True)
    if mode == "select":
        return
    arms = "SW" + challenger
    for params in [
        ("direct", "direct", "wikidata_x4", 8, 163499, arms),
        ("held", "direct", "held", 4, 163500, arms),
        ("jcc", "direct", "wikidata_x4", 4, 163501, arms, "jcc32"),
        ("native", "native", "wikidata_x4", 3, 163502, arms),
        ("pool", "pool", "wikidata_x4", 3, 163503, arms),
        ("guards", "direct", " ".join(GUARDS), 4, 163504, arms),
    ]:
        if not which or params[0] in which:
            run(*params)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("mode", choices=["dev", "select", "transfer"])
    p.add_argument("out", type=Path)
    p.add_argument("--lock", default="/workspace/peers/paid.lock")
    p.add_argument("--cells", nargs="+")
    args = p.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    measured(args.out, args.mode, args.lock, args.cells)
