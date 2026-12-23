"""Verify paired routes and compute ceilings, separately from model fitting."""
from __future__ import annotations

import argparse
from collections import Counter
import csv
from dataclasses import dataclass
import gzip
import json
from pathlib import Path
from statistics import median

import screen


@dataclass(frozen=True)
class Block:
    file: str
    id: int
    bit: int
    group: int
    n: int
    syms: int
    alpha: int
    r: int
    size: int
    route: str
    thin: int

    @property
    def held(self):
        return (self.group if self.file == "wikidata" else self.id) % 3 == 2

    def eligible(self):
        # Do not mine layout differences in copies of the same fallback.
        if not self.r:
            return ("RBS", "plain")
        # Below MIN_SEGMENTED the standard Segmented already calls walk_back.
        # Keep its staged measurement, never the better of two spellings.
        other = ("clean", "staged")
        if self.n >= 1 << 16:
            other += ("plain", "plain_staged")
        if self.route.startswith("open"):
            # Count-only refusals of Cells and its lazy variants are aliases
            # of direct Segmented. Do not credit them as extra candidates.
            legacy = ("cells",) if 10 * self.r < self.n else ()
            if 20 * self.r < 3 * self.n:
                legacy += ("lazy", "w12")
            return (*screen.OPEN, *legacy, "seg", *other)
        # A direct Segmented call can skip a failed cap pre-pass when
        # 0.15 <= r/n < 0.21. Else it is the very same path as S*.
        cap_attempt = 20 * self.r >= 3 * self.n and 100 * self.r < 21 * self.n
        return ("RBS", *other, *(("seg",) if cap_attempt else ()))


def census(path):
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    result = {}
    for row in rows:
        b = Block(row["file"], *(int(row[k]) for k in ("id", "bit", "group", "n", "syms", "alpha", "r", "bytes")),
                  row["route"], int(row["thin"]))
        assert b.n > 0 and b.size > 0 and 0 <= b.thin <= b.r <= b.n
        assert b.route in {"column", "open-fused", "open-inverted", "open-rebuilt",
                           "segmented", "segmented-rebuilt"}
        assert (b.r == 0) == (b.route == "column")
        assert (b.file, b.id) not in result
        result[b.file, b.id] = b
    assert Counter(b.file for b in result.values()) == screen.BLOCKS
    wd = json.loads((screen.ROOT / "bench/wikidata.json").read_text())
    assert Counter(b.group for b in result.values() if b.file == "wikidata") == {
        i: w["blocks"] for i, w in enumerate(wd["windows"])}
    for file, n in screen.BLOCKS.items():
        offsets = [result[file, i].bit for i in range(n)]
        assert offsets == sorted(set(offsets)) and offsets[0] == 32
    return result


def costs(path):
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert Counter((x["file"], int(x["pair"])) for x in rows) == {
        (file, i): 1 for file in screen.BLOCKS for i in range(16)}
    result = {}
    for file in screen.BLOCKS:
        data = [x for x in rows if x["file"] == file]
        both = [(int(d["direct_ns"]) / int(d["blocks"]), int(d["branch_ns"]) / int(d["blocks"]))
                for d in data]
        assert all(a > 0 and b > 0 for a, b in both)
        result[file] = dict(direct_ns=median(a for a, _ in both),
                            branch_ns=median(b for _, b in both),
                            delta_ns=median(b - a for a, b in both))
    return result


def load(directory, layout):
    info = json.loads((directory / "inputs.json").read_text())
    assert info["files"] == {k: d for k, (_, d) in screen.FILES.items()}
    assert info["layouts"] == list(screen.BUILDS) and info["arms"] == screen.ARMS
    assert info["parent"] == screen.PIN and info["rounds"] == screen.ROUNDS and info["seed"] == screen.SEED
    builds = json.loads((directory / "builds.json").read_text())
    asm = json.loads((directory / "codegen.json").read_text())
    for arm in ["census", *screen.ARMS]:
        prefix = f"{layout}/{arm}"
        build = builds[prefix]
        assert build["exe"] == asm[prefix]["exe"]
        assert build["parent"] == screen.PIN and build["rustflags"] == screen.BUILDS[layout]
        assert build["probe"] == screen.sha(screen.HERE / "probe.rs")
        assert build["screen"] == screen.sha(screen.HERE / "screen.py")
    blocks = census(directory / f"{layout}.tsv")
    assert blocks == census(directory / "default.tsv")
    result = {b: {arm: [] for arm in screen.ARMS} for b in blocks.values()}
    order = list(screen.order(screen.ARMS))
    with gzip.open(directory / f"{layout}-raw.tsv.gz", "rt") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            rn, slot, ns = (int(row[k]) for k in ("round", "slot", "ns"))
            b = blocks[row["file"], int(row["id"])]
            arm = row["arm"]
            assert b.bit == int(row["bit"]) and 0 <= slot < len(screen.ARMS)
            assert rn == len(result[b][arm]) and order[rn][slot] == arm and ns > 0
            result[b][arm].append(ns)
    assert all(len(v) == screen.ROUNDS for arms in result.values() for v in arms.values())
    return result, costs(directory / f"{layout}-cost.tsv")


def route_costs(arms, eligible):
    # An oracle evaluated on exactly the samples used to choose its winners
    # is optimistically biased, even when every arm has the same real cost.
    mids = {arm: median(arms[arm]) for arm in eligible}
    first, second = [{arm: median(arms[arm][parity::2]) for arm in eligible} for parity in (0, 1)]
    cross = (second[min(first, key=first.get)] + first[min(second, key=second.get)]) / 2
    return min(mids.values()), cross


def ceiling(data, cost, allowed=None):
    best = cross = base = star = cross_star = tax = 0
    for b, arms in data.items():
        names = b.eligible() if allowed is None else set(allowed).intersection(b.eligible())
        assert "RBS" in names
        cheap, repeatable = route_costs(arms, names)
        best += cheap
        cross += repeatable
        star += median(arms["RBS"])
        cross_star += sum(median(arms["RBS"][i::2]) for i in (0, 1)) / 2
        base += median(arms["base"])
        # Conservative: charge even the direct-call part of the microbenchmark.
        tax += cost[b.file]["branch_ns"]
    return dict(blocks=len(data), base_ms=base / 1e6, star_ms=star / 1e6,
                optimistic_ms=best / 1e6, overhead_us=tax / 1e3,
                optimistic_net_pct=100 * (1 - (best + tax) / star),
                split_star_ms=cross_star / 1e6, split_oracle_ms=cross / 1e6,
                split_net_pct=100 * (1 - (cross + tax) / cross_star))


def report(directory, split):
    result = {}
    for layout in screen.BUILDS:
        data, cost = load(directory, layout)
        part = {b: a for b, a in data.items() if split == "all" or b.held == (split == "held")}
        rows = {}
        for file in screen.FILES:
            group = {b: a for b, a in part.items() if b.file == file}
            if not group:
                continue
            rows[file] = dict(all=ceiling(group, cost),
                              open_choices=ceiling(group, cost, screen.OPEN),
                              controls=ceiling(group, cost, ("RBS", "base")),
                              routes=dict(Counter(b.route for b in group)),
                              dispatch=cost[file])
        result[layout] = rows
    return result


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("directory", type=Path)
    ap.add_argument("--split", choices=["train", "held", "all"], default="train")
    args = ap.parse_args()
    print(json.dumps(report(args.directory, args.split), indent=2))
