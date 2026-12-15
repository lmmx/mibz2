"""Audit the frozen Vec trials, or replay named cells into a new output directory."""

import argparse
import csv
import os
import random
import subprocess
import sys
import tempfile
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

here = Path(__file__).resolve().parent
target = here.parents[2] / "target/borrowed-mask-tour"
lengths = {"train": 106_200_085, "held": 103_500_111, "all": 209_700_196}
lengths.update(
    {
        "guards/" + k: v
        for k, v in {
            "runs": 20_000_375,
            "pattern": 39_200_000,
            "records": 19_200_000,
            "random": 16_000_000,
            "text": 31_750_742,
            "textx8": 254_005_936,
            "onebyte": 40_000_000,
        }.items()
    }
)


@dataclass(frozen=True)
class Cell:
    rounds: int
    modes: str
    build: str = "dispatch"
    part: str = "train"
    seed: int = 3429
    threads: int = 3
    cpus: str = "0,2,4"
    pages: bool = False

    def args(self, label):
        args = [
            label,
            *self.modes.split(),
            "--part",
            self.part,
            "--rounds",
            str(self.rounds),
            "--seed",
            str(self.seed),
            "--cpus",
            self.cpus,
            "--threads",
            str(self.threads),
        ]
        if self.pages:
            args.append("--pages")
        return args + (["--slim"] if self.build == "slim" else ["--build", self.build])

    def audit(self, label, folder, hashes):
        arms = self.modes.split()
        r = random.Random(self.seed)
        # The first permutation is for an independent full byte comparison.
        order = arms.copy()
        r.shuffle(order)
        with (folder / (label + ".tsv")).open() as f:
            rows = csv.DictReader(f, delimiter="\t")
            for i in range(self.rounds):
                if i % 2:
                    order.reverse()
                else:
                    order = arms.copy()
                    r.shuffle(order)
                for arm in order:
                    row = next(rows)
                    assert row["arm"] == arm and int(row["round"]) == i, (label, i, arm)
                    mode = arm.removesuffix("H")
                    assert self.pages or mode == arm
                    assert row["part"] == self.part and row["cpus"] == self.cpus
                    explicit = mode.startswith(("d", "o2c", "o3c"))
                    assert int(row["threads"]) == (
                        int(mode[1]) if explicit else self.threads
                    )
                    assert int(row["bytes"]) == lengths[self.part]
                    for k in ("wall_ns", "hwm_kib", "process_us", "minflt"):
                        assert int(row[k]) > 0
                    if self.pages:
                        assert (
                            abs(
                                int(row["process_us"])
                                - int(row["user_us"])
                                - int(row["system_us"])
                            )
                            <= 1
                        )
                    pooled = mode in (
                        "prefix",
                        "rescan",
                        "base",
                        "pair",
                        "base0",
                    ) or mode.startswith("d")
                    expected = pooled and not self.part.startswith("guards/")
                    assert row["pool"] == str(expected).lower(), (label, i, arm)
                    binary = self.build if mode != "plain" else "stock"
                    if self.build == "slim":
                        binary = "slim-" + mode
                    h = row["sha256"]
                    assert len(h) == 64 and int(h, 16) > 0
                    assert h == hashes.setdefault(binary, h), binary
            assert next(rows, None) is None
        return Counter(
            rows=len(arms) * self.rounds,
            checks=len(arms),
            output_bytes=lengths[self.part] * len(arms) * (1 + self.rounds),
        )


controls = "plain prefix stream open"
cases = {
    "handoff": Cell(12, "base pair stream plain", "packet"),
    "equal": Cell(16, "open base base0 open0 stream", "packetgrid"),
    "primary": Cell(24, controls + " rescan", part="held"),
    "port2": Cell(12, controls, part="held", threads=2),
    "port4": Cell(12, controls, part="held", threads=4),
    "port44": Cell(12, controls, part="held", threads=4, cpus="0,1,2,4"),
    "confirm2": Cell(24, controls, part="held", threads=2),
    "pages": Cell(
        20, "plain stream open prefix plainH streamH openH prefixH", pages=True
    ),
    "slots": Cell(
        20, "d2c2 d3c1 d3c2 open d2c2H d3c1H d3c2H openH", "dispatchslots", pages=True
    ),
    "assist": Cell(
        20, "d3c1 d3c1q d3c1z d3c2 d3c2q open d2c2", "dispatchassist", pages=True
    ),
    "reallocate": Cell(
        20,
        "d3c1 d3c1H d2c2 d2c2H d3c2 d3c2H d3c2q d3c2qH open openH",
        "dispatchassist",
        seed=68131,
        pages=True,
    ),
    "replicate": Cell(
        20,
        "d3c1 d3c1H d2c2 d2c2H d3c2 d3c2H o3c1 o3c1H o2c2 o2c2H o3c2 o3c2H",
        "dispatchreference",
        "held",
        seed=171931,
        pages=True,
    ),
    "slim-all": Cell(12, "prefix plain open", "slim", "all", seed=151909, pages=True),
}
for part in lengths:
    if part.startswith("guards/"):
        name = part.split("/")[-1]
        cases["guard-" + name] = Cell(8, "plain prefix stream", part=part)
        if name in ("pattern", "records", "runs"):
            cases["check-" + name] = Cell(30, "plain prefix stream", part=part)
            cases["slim-" + name] = Cell(
                24, "prefix plain", "slim", part, seed=151909, pages=True
            )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument(
        "--run",
        nargs="+",
        choices=sorted(cases),
        help="requires the prepared binaries and inputs",
    )
    opt = p.parse_args()
    folder = here / "data"
    if opt.run:
        assert len(set(opt.run)) == len(opt.run)
        folder = Path(tempfile.mkdtemp(prefix="replay-", dir=target))
        print("BORROWED_RESULTS=" + str(folder), flush=True)
    hashes = {}
    totals = Counter()
    for label in opt.run or cases:
        cell = cases[label]
        if opt.run:
            subprocess.run(
                [sys.executable, here / "whole.py", *cell.args(label)],
                env=dict(os.environ, BORROWED_RESULTS=str(folder)),
                check=True,
            )
        totals.update(cell.audit(label, folder, hashes))
    for name, h in sorted(hashes.items()):
        print(h, name)
    print(
        "cells",
        len(opt.run or cases),
        "measured",
        totals["rows"],
        "byte checks",
        totals["checks"],
        "bytes including checks",
        totals["output_bytes"],
    )


if __name__ == "__main__":
    main()
