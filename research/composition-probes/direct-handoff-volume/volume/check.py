#!/usr/bin/env python3
"""Verify each instrumented block against the independently audited control."""

import argparse
import csv
import itertools
from pathlib import Path

import build
from build import inputs, local, stage
import dispatch
import read_s

PRIOR = stage.HERE / "results-S"
FIELDS = build.STOCK.split()
CAP = FIELDS[-3:]
PUBLISHED = "tape next segments slots widths long pre runs".split()
# Bit positions, order, instrumentation and allocator history can differ between files.
LOGICAL = ["route", "level", "crc", "len", *FIELDS[:-3]]
X1, X4, DISTINCT, HOLD = inputs.PRIMARY


def layout(tokens):
    assert tokens[0] == "layout"
    keys = tokens[1::2]
    assert keys == "buffer plan pending optional_plan work program run".split()
    info = dict(zip(keys, map(int, tokens[2::2]), strict=True))
    assert min(info.values()) > 0
    assert info["pending"] >= info["buffer"] and info["optional_plan"] >= info["plan"]
    return info


def validate(r, sizes):
    assert r["route"] in ("program", "settled", "literal", "runs")
    assert all(r[k] >= 0 for k in FIELDS)
    if r["route"] == "program":
        assert 0 < r["tape"] <= r["paged"] and r["tape"] % 2 == 0
        assert r["paged"] % 512 == r["segments"] % 6 == r["next"] % 2 == 0
        assert r["paged"] // 512 == r["segments"] // 6 + r["next"] // 2
        assert r["paged"] - r["tape"] <= 512 * (r["segments"] // 6)
        assert r["widths"] * 16 == r["slots"] and 0 < r["used"] <= r["widths"]
        assert r["used"] <= r["tape"] // 2 and r["pre"] == r["runs"] == 0
        if r["ranks"]:
            assert r["tape"] == 2 * r["links"]
    else:
        assert not any(r[k] for k in FIELDS[:8])
        if r["route"] == "runs":
            assert r["runs"] > 0 and r["runs"] % sizes["run"] == 0
        else:
            assert r["runs"] == 0 and r["pre"] == r["len"]
    assert r["paged"] + r["runs"] + r["pre"] <= r["cap"]
    assert r["next"] + r["segments"] <= r["header_cap"]
    assert r["slots"] + r["widths"] + r["long"] <= r["dict_cap"]


def logical(xs):
    return [tuple(r[k] for k in LOGICAL) for r in xs]


def inventory(scratch, name):
    out = scratch / "out"
    prior = next(
        x.split()
        for x in (PRIOR / "blocks.txt").read_text().splitlines()
        if x.startswith("blocks " + name + " ")
    )
    hashes = dict(zip(prior[5::2], prior[6::2], strict=True))
    assert list(hashes) == local.ARMS
    n = int(prior[2])
    inputs_row = next(
        x.split()
        for x in (PRIOR / "manifest.txt").read_text().splitlines()
        if x.startswith(name + " ")
    )
    direct = inputs.compressed(stage.ROOT / "corpora", scratch / "guards", scratch / "inputs", name)
    raw = scratch / "inputs" / (name + ".raw")
    for i, file in enumerate((direct, raw), 1):
        assert (
            file.stat().st_size == int(inputs_row[i]) and inputs.digest(file) == inputs_row[i + 2]
        )
    return out, hashes, n, int(inputs_row[2])


def collect(name, arm, align, spec):
    out, hashes, n, actual = spec
    log = out / ("stock-" + align) / (name + "-" + arm)
    oracle = out / ("blocks-" + align) / (name + "-" + arm)
    assert inputs.digest(oracle) == hashes[arm]
    original = list(read_s.parse_blocks(oracle))
    with log.open() as f:
        sizes = layout(f.readline().split())
        reader = csv.DictReader(f, delimiter=" ")
        assert reader.fieldnames == [*original[0], *FIELDS]
        rows = []
        for i, (old, sample) in enumerate(zip(original, reader, strict=True)):
            assert sample.keys() == set(reader.fieldnames)
            assert all(sample[k] == str(value) for k, value in old.items())
            assert old["block"] == i
            rec = {**old, **{k: int(sample[k]) for k in FIELDS}}
            validate(rec, sizes)
            rows.append(rec)
    assert len(rows) == n and sum(r["len"] for r in rows) == actual
    return sizes, rows, inputs.digest(log)


def payload(row):
    return sum(row[k] for k in PUBLISHED)


def capacities(row):
    return sum(row[k] for k in CAP)


def report(scratch):
    common = None
    all_rows = {}
    print(
        "file blocks size unpadded_payload tape paged next segments slots widths long distinct_codes pre runs"
    )
    print(
        "notes file buffer_plus_plan program_share tape_over_output page_slack_over_tape dict_use_by_ID"
    )
    print("peak file arm layout retained_buffer_max sum_at_publication sha256")
    for name in build.FILES:
        spec = inventory(scratch, name)
        for arm, align in itertools.product(local.ARMS, local.LAYOUTS):
            sizes, rows, digest = collect(name, arm, align, spec)
            if common is None:
                common = sizes
                print("layout", *(f"{k}={v}" for k, v in sizes.items()))
            assert common == sizes
            if name not in all_rows:
                all_rows[name] = rows
            assert logical(all_rows[name]) == logical(rows)
            print(
                "peak",
                name,
                arm,
                align,
                max(map(capacities, rows)),
                sum(map(capacities, rows)),
                digest,
            )
        size = sum(r["len"] for r in rows)
        calls = sum(map(payload, rows))
        inline = (common["buffer"] + common["plan"]) * len(rows)
        counts = {k: sum(r[k] for r in rows) for k in FIELDS[:-3]}
        print(name, len(rows), size, calls, *counts.values())
        share = sum(payload(r) for r in rows if r["route"] == "program") / calls
        vals = [
            share,
            counts["tape"] / size,
            (counts["paged"] - counts["tape"]) / max(1, counts["tape"]),
            counts["used"] / max(1, counts["widths"]),
        ]
        print("notes", name, inline, *(f"{v:.7f}" for v in vals))
    return common, all_rows


def check_cross_file(sizes, records):
    x, d = records[X4], records[DISTINCT]
    assert logical(x) == logical(records[X1]) * 4
    assert logical(d[: len(records[HOLD])]) == logical(records[HOLD])
    # Inspect older m, never use it to fill a row.
    old = dispatch.sources()[0]
    assert len(old) == len(records[X1])
    mismatches = [r["tape"] - 2 * int(o["m"]) for r, o in zip(x, old * 4, strict=True)]
    print(
        "four equal copies, distinct prefix equal. count opposite earlier m, signed and absolute difference",
        sum(t != 0 for t in mismatches),
        sum(mismatches),
        sum(map(abs, mismatches)),
    )

    def group(rows):
        size = sum(r["len"] for r in rows)
        p = sum(map(payload, rows))
        tape = sum(r["tape"] for r in rows)
        share = sum(payload(r) for r in rows if r["route"] == "program") / p
        slack = sum(r["paged"] - r["tape"] for r in rows) / tape
        return size, p, tape, share, slack

    nx, px, tx, sx, fx = group(x)
    nd, _, td, sd, _ = group(d)
    table = sum(r["widths"] + r["slots"] for r in x)
    inline = (sizes["buffer"] + sizes["plan"]) * len(x)
    print(
        "x4 forecast inputs",
        table,
        px,
        f"inline={inline / px:.7f}",
        f"page_over_11_delta={fx - 0.11:.7f}",
    )
    decisions = [
        ("cost_map_tape", tx == 212_540_648),
        ("page_slack_upper", fx <= 0.19),
        ("tables", 100_000_000 <= table <= 180_000_000),
        ("exposed_bytes", 300_000_000 <= px <= 540_000_000),
        ("buffer", sizes["buffer"] < 128),
        ("inline_fraction", inline < 0.002 * px),
        ("distinct_tape", 1_180_000_000 <= td <= 1_230_000_000),
        ("higher_code_load", td * nx > tx * nd),
        ("program_x4", sx > 0.99),
        ("program_distinct", sd > 0.95),
    ]
    for key, yes in decisions:
        print("forecast", key, "held" if yes else "miss")
    print("forecasts", sum(t[1] for t in decisions), "/", len(decisions))


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    args = cli.parse_args()
    check_cross_file(*report(args.scratch.resolve()))
