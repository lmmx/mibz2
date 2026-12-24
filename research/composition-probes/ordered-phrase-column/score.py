#!/usr/bin/env python3
"""Rescore constructor timing rows with the one release price vector."""

from __future__ import annotations

from collections import defaultdict
from statistics import median
import sys

from cost import (
    C1,
    HERE,
    P,
    MODE,
    BASE_MS,
    PASS_OTHER,
    plan,
    post_edit,
    price,
    read,
    totals,
    wall,
    ns,
)


def score(name, ref, times, arm="a+"):
    """Check all 12 pairs per block and transfer the ratio of summed medians."""
    expected = {r["block"]: r for r in ref if r["route"].startswith("open_") and r["arm"] == "id"}
    grouped = defaultdict(list)
    for r in times:
        key = r["block"]
        ctl = expected[key]
        assert (r["split"], r["runs"], r["records"]) == (
            ctl["split"],
            ctl["input_runs"],
            ctl["input_records"],
        )
        grouped[key].append(r)
    assert expected.keys() == grouped.keys()
    for group in grouped.values():
        assert [int(r["round"]) for r in group] == list(range(12))
        assert sum(int(r["first"]) for r in group) == 6
    sums = totals(ref)
    base = sums["id"]
    budget = price(base, sums[arm])

    def time(key):
        return sum(median(int(r[key]) for r in g) for g in grouped.values())

    loop = BASE_MS["pass1"] - PASS_OTHER
    ratio = time("zip_ns") / time("pass1_ns")
    projected = loop * ratio
    per_run = ns(projected, C1["mtf_runs"] * base["input_runs"] / base["input_records"])
    raw = time("zip_ns") / base["input_runs"]
    ctrl = time("pass1_ns") / base["input_runs"]
    residual = loop - budget["save_pass1"]
    # The fuse ceiling erases all post-translation Pass1 loop charges,
    # even though the constructor does not provide the work for free.
    print(name)
    print(
        "  VM total medians ms %.4f / %.4f, ns per maximal run %.4f / %.4f, ratio %.4f"
        % (time("zip_ns") / 1e6, time("pass1_ns") / 1e6, raw, ctrl, ratio)
    )
    print(
        "  x4 transfer %.4f core-ms, %.4f ns/run, allowed +%.4f, fixed +%.4f, fused %.4f, fused-high %.4f"
        % (
            projected,
            per_run,
            budget["inc_run"],
            budget["fixed_run"],
            budget["fused_run"],
            budget["fused_high"],
        )
    )
    print(
        "  optimistic wall ms paid %.4f, all post Pass1 gone %.4f. Need VM scale <= %.4f or <= %.4f fused-high vs %.4f inferred"
        % (
            wall(budget["gross"] - projected),
            wall(budget["gross"] + residual - projected),
            budget["inc_run"] / raw,
            budget["fused_high"] / raw,
            per_run / raw,
        )
    )
    print(
        "  zero-gain fused-high ns/run %.4f. Peak live scratch B %d (excludes stack, capacity)"
        % (budget["even_fused_high"], max(int(r["live_bytes"]) for r in times))
    )
    return per_run, budget


def breadth():
    """Check unchanged fallback prices on all non-Open guard routes."""
    print("Unchanged route projections, ms x1. Only an Open route can incur the change.")
    r = read(HERE / "guard.tsv")
    for corpus in ("text", "runs", "pattern", "records", "random"):
        src = [x for x in r if x["arm"] == "id" and x["corpus"] == corpus]
        p = P.predict_corpus(plan.IdeaSpec(name="same on non-Open"), corpus, MODE)
        assert p["blocks_total"] == len(src) and p["blocks_open"] == 0
        assert p["base_wall_ms"] == p["pred_wall_ms"]
        assert all(x["route"].startswith("non_open") for x in src)
        print(corpus, len(src), round(p["base_wall_ms"], 6), round(p["delta_wall_ms"], 6))


def main(folder):
    """Rescore default and aligned builds on each frozen split."""
    arm = {"A": "a+", "B": "d+"}[folder]
    src = HERE if folder == "A" else HERE / folder
    valid = read(HERE / "train.tsv") + read(src / "hold.tsv")
    ref = post_edit(
        [r for r in valid if r["arm"] in ("id", arm)],
        HERE / "edits.tsv" if folder == "A" else src / "visits.tsv",
    )
    for mode in ("default", "jcc32"):
        times = read(HERE / folder / (mode + ".tsv"))
        for part in ("train", "hold", "all"):

            def selected(r):
                return part == "all" or r["split"] == part

            score(
                folder + "/" + mode + "/" + part,
                list(filter(selected, ref)),
                list(filter(selected, times)),
                arm,
            )
    breadth()


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "A")
