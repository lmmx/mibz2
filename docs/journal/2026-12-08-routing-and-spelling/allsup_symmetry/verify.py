#!/usr/bin/env python3
"""Verify both supplied sources, their CSVs and a direct singleton replay."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import subprocess as sp
import sys

here = Path(__file__).resolve().parent
pr = here / "pair_transport" / "followup"
pt = here / "pair_transport"
depths = (1, 2, 3, 7)


def match(left, right):
    if left.read_bytes() != right.read_bytes():
        raise ValueError(f"mismatch {left} and {right}")


def run(args, out=None, cwd=here):
    if out is None:
        sp.run(args, cwd=cwd, check=True)
    else:
        with out.open("wb") as f:
            sp.run(args, cwd=cwd, stdout=f, check=True)


def records(path):
    with path.open(newline="") as f:
        return list(csv.DictReader(f))


def save(path, rows):
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("columns", type=Path)
    parser.add_argument("work", type=Path, help="new output directory")
    args = parser.parse_args()
    data, work = args.columns.resolve(), args.work.resolve()
    work.mkdir()
    py = [sys.executable, "-B"]
    for folder in [pt, pr]:
        for line in (folder / "SHA256SUMS").read_text().splitlines():
            digest, name = line.split()
            assert hashlib.sha256((folder / name).read_bytes()).hexdigest() == digest
    assert json.loads((here / "manifest.json").read_text()) == json.loads(
        (data / "manifest.json").read_text()
    )
    run([*py, here / "reference.py", data, work], work / "input.csv")
    match(work / "input.csv", here / "input.csv")
    run([*py, pt / "run_pair_transport.py", data, work / "dense.csv"])
    match(work / "dense.csv", here / "reproduction/pair_transport_rerun.csv")
    run([*py, pr / "run.py", data, work])
    for f in ("blocks.csv", "pooled.csv"):
        match(work / f, pr / f)
    cxx = ["g++", "-O3", "-std=c++17"]
    run([*cxx, pr / "fields.cpp", "-o", work / "fields"])
    run([work / "fields", "--self-test"])
    run(
        [
            work / "fields",
            *sorted(b["file"] for b in json.loads((here / "manifest.json").read_text())["blocks"]),
        ],
        work / "fields.csv",
        data,
    )
    match(work / "fields.csv", pr / "fields.csv")
    run([*py, here / "orbits.py", data], work / "orbits.csv")
    match(work / "orbits.csv", here / "orbits.csv")
    run([*cxx, here / "singleton.cpp", "-o", work / "single"])
    labels = "depth singles singleton_primary paths interval_steps joins le15 le63".split()
    paths, summary = [], []
    dense = {(v["file"], int(v["depth"])): v for v in records(work / "dense.csv")}
    real = {(v["file"], int(v["depth"])): v for v in records(work / "blocks.csv")}
    audit = {(int(v["block"]), int(v["depth"])): v for v in records(work / "orbits.csv")}
    for b in records(work / "input.csv"):
        n = int(b["block"])
        fn = f"block-{n}.L"
        output = sp.check_output([work / "single", data / fn, b["primary"]], text=True)
        assert len(output.splitlines()) == 4
        for line in output.splitlines():
            row = dict(zip(labels, map(int, line.split(","))))
            d = row["depth"]
            assert row["singles"] == int(real[fn, d]["singles"])
            assert row["paths"] == int(real[fn, d]["jobs"])
            paths.append(dict(block=n, **row))
        row = dict(b, open16=audit[n, 1]["open16"])
        for d in depths:
            r, f, g = dense[fn, d], real[fn, d], audit[n, d]
            assert r["period"] == f["period"] == b["n"]
            assert r["visits"] == r["anchors"] == g["hamming_visits"]
            assert r["edits"] == f["prior_edits"] and r["affected"] == f["affected"]
            assert f["open16"] == row["open16"]
            row["hamming_" + str(d)] = r["visits"]
            row["bounded_" + str(d)] = f["visits"]
            row["compact_" + str(d)] = g["packed_transitions"]
        row["all_depths"] = "exact"
        summary.append(row)
    for d in depths:
        r = next(r for r in records(pt / "historical-counts.csv") if int(r["depth"]) == d)
        assert sum(int(v["hamming_" + str(d)]) for v in summary) == int(
            r["historical_initial_final_visits"]
        )
        assert sum(int(v["bounded_" + str(d)]) for v in summary) == int(r["followup_outer_visits"])
    assert tuple(
        sum(row[k] for row in paths if row["depth"] == 3)
        for k in ("singles", "paths", "interval_steps", "le15", "le63")
    ) == (704890, 74503, 576242, 63023, 74433)
    save(work / "singleton.csv", paths)
    save(work / "expected.csv", summary)
    for name in ("singleton.csv", "expected.csv"):
        match(work / name, here / name)
    print("All six hashes, both bundles, all 24 rows and the singleton replay agree.")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    main()
