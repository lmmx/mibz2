#!/usr/bin/env python3
"""Verify each stop point, repeat, ordinary input and layout. Write only aggregates."""

import argparse
from collections import Counter
import csv
from itertools import groupby
from pathlib import Path

import build
from build import inputs, local, stage
import read_s

COMMON = (
    "block bit end level crc len route ranks links bands baseline_keys aa chunk_cross "
    "epoch_cross recovered keys probes"
).split()
OBS = "attempt entered graph tape budget need short run_enter run_tape vetoes".split()
PRIOR = stage.HERE / "results-S/blocks.txt"
TRIALS = 5


def rows(path):
    """Read an exact schema, without dropping errors, extra fields or tests."""
    with path.open() as source:
        reader = csv.DictReader(source, delimiter=" ")
        assert reader.fieldnames == COMMON + OBS
        for line in reader:
            assert None not in line
            row = {k: v if k in ("route", "crc") else int(v) for k, v in line.items()}
            assert all(row[k] >= 0 for k in OBS)
            assert row["route"] in ("program", "settled", "runs", "literal")
            assert row["graph"] == row["ranks"]
            assert 0 <= row["recovered"] <= row["ranks"] <= row["entered"] <= 1
            assert 0 <= row["tape"] <= row["ranks"]
            assert 0 <= row["run_tape"] <= row["run_enter"] <= 1
            assert 0 <= row["short"] <= 1
            if row["short"]:
                assert row["need"] > row["budget"] >= 65536
                assert row["need"] == (row["links"] // 256 + 98) * 512
                assert row["tape"] == 0 and row["run_enter"] == 1
            if row["tape"]:
                assert 0 < row["need"] <= row["budget"]
            yield row


def validate(attempts, item, i, first):
    """Check natural capture and every injected failure against the ordinary path."""
    assert first["block"] == i and first["attempt"] == first["vetoes"] == 0
    assert (first["route"] == "program") == (first["tape"] + first["run_tape"] == 1)
    assert first["end"] > first["bit"] and first["len"] > 0
    if item == build.EDGE:
        length, level = (440_000, 5) if i % 2 else (66_560 + ((i // 2) % 4) * 1024, 1)
        assert first["len"] == length and first["level"] == level
    if not first["tape"]:
        assert len(attempts) == 1
        return
    assert len(attempts) == TRIALS and first["run_enter"] == 0
    for index, a in enumerate(attempts):
        assert index == a["attempt"]
        assert all(a[k] == first[k] for k in COMMON if k != "route")
    assert attempts[-1] == {**first, "attempt": TRIALS - 1}
    for index, a in enumerate(attempts[1:-1], 1):
        assert a["vetoes"] == 1 + (index == 3)
        assert a["run_enter"] == 1 and a["short"] == 0
        assert (a["route"] == "program") == bool(a["run_tape"])
        assert a["tape"] == (index > 1)
        assert a["need"] == (first["need"] if index > 1 else 0)
        if index == 3:
            assert a["route"] != "program"


def verify(out, item, arm, layout):
    """Reconcile all ordinary rows with their independent previous transcripts."""
    path = out / f"retry-{layout}" / f"{item}-{arm}"
    reference = []
    if item != build.EDGE:
        prior = next(
            x.split()
            for x in PRIOR.read_text().splitlines()
            if x.startswith("blocks " + item + " ")
        )
        control = out / f"blocks-{layout}" / f"{item}-{arm}"
        assert inputs.digest(control) == dict(zip(prior[5::2], prior[6::2], strict=True))[arm]
        reference = list(read_s.parse_blocks(control))
        assert len(reference) == int(prior[2])
    ordinary = []
    clean = []
    for i, (block, group) in enumerate(groupby(rows(path), key=lambda r: r["block"])):
        assert i == block
        attempts = list(group)
        first = attempts[0]
        validate(attempts, item, i, first)
        if reference:
            assert {k: first[k] for k in COMMON} == reference[i]
        ordinary.append(first)
        clean.extend(read_s.stable(r) for r in attempts)
    assert len(ordinary) == (len(reference) if reference else 256)
    return inputs.digest(path), ordinary, clean


def tally(primary, name, ordinary, clean):
    """Summarize workload size and routes, keeping injected and real refusals apart."""
    routes = [Counter(r["route"] for r in clean if r["attempt"] == j) for j in range(TRIALS)]
    short = sum(r["short"] for r in ordinary)
    followed = sum(a["short"] * b["tape"] for a, b in zip(ordinary, ordinary[1:]))
    captures = sum(r["tape"] for r in ordinary)
    assert len(clean) == len(ordinary) + 4 * captures
    assert sum(r["vetoes"] for r in clean) == 4 * captures
    assert routes[4] == Counter(program=captures)
    print(
        "sample",
        name,
        len(ordinary),
        captures,
        short,
        followed,
        len(clean),
        sum(r["len"] for r in clean),
        sum(r["vetoes"] for r in clean),
    )
    for j in range(TRIALS):
        if routes[j]:
            print("route", name, j, " ".join(f"{k}={v}" for k, v in sorted(routes[j].items())))
    if name == build.EDGE:
        print("natural_successor_forecast", followed, 8, "met" if followed >= 8 else "miss")
        fallback = Counter(r["route"] for r in ordinary if r["short"])
        print("short_fallback", *sorted(fallback.items()))
        for prev, current in zip(ordinary, ordinary[1:]):
            if prev["short"] and not current["tape"]:
                print(
                    "other_successor",
                    current["block"],
                    current["route"],
                    "entered",
                    current["entered"],
                    "runs_program",
                    current["run_tape"],
                )
        for j in (1, 2, 3):
            sizes = Counter(
                "short" if r["len"] < 440000 else "long"
                for r in clean
                if r["attempt"] == j and r["route"] == "settled"
            )
            print("settled_after", j, *sorted(sizes.items()))
        for n in sorted(set(r["len"] for r in ordinary)):
            group = [r for r in ordinary if r["len"] == n]
            print(
                "budget",
                n,
                len(group),
                *(sum(r[k] for r in group) for k in ["entered", "graph", "short", "tape"]),
            )
    else:
        primary.update(
            blocks=len(ordinary),
            captures=captures,
            early=routes[1]["program"],
            late=routes[2]["program"],
            plans=len(clean),
            bytes=sum(r["len"] for r in clean),
            vetos=sum(r["vetoes"] for r in clean),
        )


def report(scratch, files):
    """Require bitwise agreement between layouts and semantic agreement between arms."""
    totals = Counter()
    print("sample file blocks captures short followed plans bytes vetoes")
    print("budget bytes blocks entries graphs short captured")
    for name in files:
        if name == build.EDGE:
            for suffix in (".bz2", ".raw"):
                fp = scratch / "inputs" / (name + suffix)
                print("stream", fp.name, fp.stat().st_size, inputs.digest(fp))
        first = None
        for arm in local.ARMS:
            observed = []
            for layout in local.LAYOUTS:
                digest, ordinary, clean = verify(scratch / "out", name, arm, layout)
                observed.append(digest)
                if first is None:
                    first = clean
                else:
                    assert first == clean
            assert len(set(observed)) == 1
            print("matching", name, arm, observed[0])
        tally(totals, name, ordinary, clean)
    if files == build.FILES:
        print("original", *(f"{k}={v}" for k, v in totals.items()))
        assert totals["blocks"] == 6166 and totals["captures"] == 4281
        for key in ("early", "late"):
            print(
                "runs_program",
                key,
                f"{totals[key] / totals['captures']:.6f}",
                "met" if 100 * totals[key] >= 95 * totals["captures"] else "miss",
            )


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("--names", nargs="+", choices=build.FILES, default=build.FILES)
    args = cli.parse_args()
    report(args.scratch.resolve(), args.names)
