#!/usr/bin/env python3
"""Rebuild standalone probes against the local, unpatched library.

Invoke any subset, e.g. python3 replay.py test train
The tables are small enough to compare row-for-row with the evidence.
"""

from __future__ import annotations

import bz2
import csv
import hashlib
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COST = ROOT / "research/cost-map"
sys.path.insert(0, str(COST))
from census_corpora import CORPORA

OUT = ROOT / "target/ordered-phrase-column"
WIKI = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
TRAIN_ARMS = "id,a+,a-,b+,b-,c+,c-,d+,d-"


def read(path):
    """Read one tab-separated block ledger."""
    with open(path, newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def crosscheck(rows):
    """Control has the production two-list order, not a run-count proxy."""
    stock = {(r["corpus"], r["block"]): r for r in read(COST / "results/all-corpora-blocks.tsv")}
    induction = {r["block"]: r for r in read(COST / "results/block-costs.tsv")}
    checked = set()
    gaps = []
    for row in rows:
        key = (row["corpus"], row["block"])
        if row["arm"] != "id":
            assert key in checked
            continue
        assert key not in checked
        checked.add(key)
        pairs = dict(
            n="n",
            out_bytes="out_bytes",
            p="orig_ptr",
            syms="huff_syms",
            input_records="records",
            input_runs="mtf_runs",
            route="route_10t",
        )
        for k, field in pairs.items():
            assert row[k] == stock[key][field], (key, k, row[k], stock[key][field])
        if not row["route"].startswith("open_"):
            continue
        assert key[0] == "wikidata"
        old = induction[key[1]]
        for k in (
            "m strips init_nodes final_nodes steps self_close bot_wins top_wins equal "
            "puts put_bytes bands long_bands"
        ).split():
            assert row[k] == old[{"long_bands": "bands_long"}.get(k, k)], (key, k)
        # Historical driver counts hook hits, not all width-weighted LONG visits.
        # Our count is checked against the newer total across all blocks below.
        delta = int(row["long_spells"]) - int(old["long_spells"])
        assert delta >= 0
        gaps.append(delta)
    print(
        f"{len(checked)} routes, {len(gaps)} Open, LONG vs historical hooks "
        f"+{sum(gaps)} on {sum(x != 0 for x in gaps)} blocks",
        file=sys.stderr,
    )
    if len(gaps) == 233:
        assert sum(gaps) == 1708133 - 1707792
        # RLE1 edits change the spelling class of a visit. These are different
        # observables. Match the post-edit count to the real Program instead.
        edits = read(HERE / "edits.tsv")
        totals = read(COST.parent / "explorations/long-visit-residual/results/totals.tsv")
        ref = next(r for r in totals if r["stream"] == "real")
        ctrl = [r for r in edits if r["arm"] == "id"]
        assert len(ctrl) == 233
        assert sum(int(r["sealed_long"]) for r in ctrl) == 1708133
        assert sum(int(r["post_long"]) for r in ctrl) == int(ref["long_visits"]) == 1708051
        assert sum(int(r["m"]) for r in ctrl) == int(ref["codes"])
        assert sum(int(r["edits"]) for r in ctrl) == 12026
        print("Sealed 1708133, after edits 1708051 matches Program", file=sys.stderr)
    return checked


def run(*args, **kwargs):
    """Run a checked local command from the crate root."""
    subprocess.run(args, cwd=ROOT, check=True, **kwargs)


def build(test=False, module="main.rs", exe="phrase"):
    """Build a standalone probe without source edits in the crate."""
    OUT.mkdir(exist_ok=True, parents=True)
    run("cargo", "build", "--release", "--locked", "--lib", "--features", "moonshot")
    binary = OUT / (exe + ("-tests" if test else ""))
    run(
        "rustc",
        "--edition=2021",
        "-O",
        "-C",
        "overflow-checks=on",
        "-D",
        "warnings",
        "--extern",
        "mibz2=target/release/libmibz2.rlib",
        "-L",
        "dependency=target/release/deps",
        HERE / module,
        *(["--test"] if test else []),
        "-o",
        binary,
    )
    return binary


def fixture():
    """Make a short concatenation with both admission outcomes."""
    path = OUT / "fixture.bz2"
    path.write_bytes(bz2.compress(bytes(range(32)) * 30, 1) + bz2.compress(bytes(range(128)), 1))
    return path


def rescue(binary, folder, arm):
    """Compare the two-range replay against its checkpoint."""
    rows = []
    for name in ("hold", "guard", "visits"):
        pairs = CORPORA[1:] if name == "guard" else CORPORA[:1]
        path = OUT / (folder + "-" + name + ".tsv")
        with path.open("wb") as f:
            run(binary, "id," + arm, name, *(x for pair in pairs for x in pair), stdout=f)
        if name != "visits":
            rows.extend(read(path))
        assert path.read_bytes() == (HERE / folder / (name + ".tsv")).read_bytes(), path
    assert len(crosscheck(rows)) == 235


def main(parts):
    """Rebuild selected tables in target and compare every byte."""
    os.environ.pop("QUICK", None)
    if "C" in parts:
        hist = build(False, "potential.rs", "potential")
        path = OUT / "potential.tsv"
        with path.open("wb") as f:
            run(hist, CORPORA[0][1], HERE / "train.tsv", stdout=f)
        assert path.read_bytes() == (HERE / "C/potential.tsv").read_bytes()
        binary = build()
        path = OUT / "singleton.tsv"
        with path.open("wb") as f:
            run(binary, "id", "singleton", *(v for pair in CORPORA for v in pair), stdout=f)
        assert path.read_bytes() == (HERE / "C/blocks.tsv").read_bytes()
    if "B" in parts:
        rescue(build(), "B", "d+")
    if "test" in parts:
        test = build(True)
        run(test, "--nocapture", env=dict(os.environ, PHRASE_FIXTURE=str(fixture())))
    if any(name in parts for name in ["train", "hold", "guard"]):
        binary = build()
        assert hashlib.sha256(CORPORA[0][1].read_bytes()).hexdigest() == WIKI
        rows = []
        for split in ("train", "hold", "guard"):
            if split not in parts:
                continue
            pairs = CORPORA[1:] if split == "guard" else CORPORA[:1]
            path = OUT / (split + ".tsv")
            arms = TRAIN_ARMS if split == "train" else (HERE / "LOCK").read_text().strip()
            with path.open("wb") as f:
                run(binary, arms, split, *(x for pair in pairs for x in pair), stdout=f)
            batch = read(path)
            assert (
                sum(r["arm"] == "id" for r in batch) == dict(train=217, hold=214, guard=21)[split]
            )
            assert len(batch) == sum(r["arm"] == "id" for r in batch) * len(arms.split(","))
            rows.extend(batch)
            assert path.read_bytes() == (HERE / path.name).read_bytes(), path
        if "hold" in parts and "train" in parts:
            path = OUT / "edits.tsv"
            with path.open("wb") as f:
                run(binary, (HERE / "LOCK").read_text().strip(), "visits", *CORPORA[0], stdout=f)
            assert path.read_bytes() == (HERE / path.name).read_bytes()
        crosscheck(rows)


if __name__ == "__main__":
    main(sys.argv[1:] or ["test", "train", "hold", "guard", "B", "C"])
