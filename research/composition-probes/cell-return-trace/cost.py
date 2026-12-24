"""Exact charged actions of a complete inverse on a union of whole strips.

Each original command row traversed in the reflected direction gives a
unique addressed (exit, offset). An itinerary band of width w and height h
uses w(h+1) distinct rows. Tracing its first row performs h successful
translations and one terminal lookup, and records h+1 bytes. Thick-only
cycles, if any, must be excluded from the area. No assumption that a
nonprimitive column is a single cycle is needed.

Hiding a join at the end of construction cannot be credited again as
a spelling or tour gain. This module holds both of those fixed.
"""

import csv
from collections import Counter
from math import isclose
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MAP = ROOT / "research/cost-map"
sys.path.insert(0, str(MAP))
import plan

ROUTE = "10t_direct"
P = plan.CostPlanner(release="0.5.35")
X = P.predict(plan.IdeaSpec(name="shipped"), ROUTE)
WALL = X["baseline"]["wall_ms"]
GOAL = P.c1["out_bytes_all"] * 4 / 1e7
KAPPA = X["predicted"]["kappa_worker"]
ALPHA = plan.COMPOSITION_OVERLAP_ALPHA
PARTS = ("elim_construct", "elimination", "elim_seal")
PRICES = [X["stages"][s]["base_ms"] for s in PARTS]
CREDIT = sum(PRICES)


def need(target, alpha=ALPHA):
    """Net x4 core-ms to reach a faster wall, with one positive haircut."""
    return (WALL - target) / (KAPPA * (1 - alpha))


def ceiling(target, scale=1):
    """Maximum candidate / shipped ratio at the frozen wall target.

    For scale sensitivity leave the total wall anchor fixed. The residual
    absorbs a change of the attribution to the construction boundary.
    """
    return 1 - need(target) / (CREDIT * scale)


def wall(r, scale=1, extra=0):
    """extra is all unpaid x4 work in core-ms."""
    saved = (1 - r) * CREDIT * scale - extra
    return WALL - KAPPA * (saved - ALPHA * max(0, saved))


def check(r):
    """Cross-check aggregate ratio pricing against the executable planner."""
    item = plan.IdeaSpec(name="complete exits", price_deltas={p: f"{r}x" for p in PARTS})
    result = P.predict(item, ROUTE)
    # The production planner groups all three terms into a single stage.
    # Our prospective gate also reserves room for overlap in a future composition.
    assert not result["predicted"]["overlap_applied"]
    simple = WALL - KAPPA * (1 - r) * CREDIT
    assert isclose(result["predicted"]["wall_ms"], simple, abs_tol=1e-7)
    adjusted, _ = plan.apply_composition_overlap(WALL, simple)
    assert isclose(adjusted, wall(r), abs_tol=1e-7)


def rows(path):
    with path.open() as f:
        yield from csv.DictReader(f, delimiter="," if path.suffix == ".csv" else "\t")


def archived():
    """Require correspondence of four independent count columns in the archived probes."""
    panel = list(rows(MAP / "results/all-corpora-blocks.tsv"))
    active = Counter((x["corpus"], x["route_10t"]) for x in panel if int(x["is_open_10t"]))
    assert active == {("wikidata", "open_outright"): 198, ("wikidata", "open_dense"): 35}
    print("activated", sorted(active.items()))
    print(
        "bypassed",
        sorted(
            Counter(
                (x["corpus"], x["route_10t"]) for x in panel if not int(x["is_open_10t"])
            ).items()
        ),
    )
    prior = ROOT / "docs/journal/2026-11-18-open-return/evidence/blocks.csv"
    q = [x for x in rows(prior) if x["corpus"] == "wikidata"]
    route = [x for x in panel if x["corpus"] == "wikidata"]
    real = list(rows(MAP / "results/block-costs.tsv"))
    out = []
    for old, block, r in zip(q, real, route, strict=True):
        assert old["ordinal"] == block["block"] == r["block"]
        assert old["n"] == block["n"] == r["n"]
        assert r["is_open_10t"] == block["is_open"]
        if not int(block["is_open"]):
            continue
        assert old["m"] == block["m"] == r["m"]
        assert old["H"] == block["strips"] == r["strips"]
        assert old["B"] == old["induced_B"] == block["bands"]
        assert old["U"] == old["induced_U"]
        assert old["steps"] == block["steps"]
        line = {k: int(old[k]) for k in "n m H U B A nonempty unit_work".split()}
        assert line["U"] <= line["A"] and line["B"] <= line["m"]
        assert line["A"] + line["m"] == line["n"]
        out.append(line)
    assert len(real) == 431 and len(out) == 233
    return out


def groups():
    return (("train", slice(117)), ("held", slice(117, None)), ("all", slice(None)))


def fmt(xs):
    return " ".join(f"{x:.6f}" for x in xs)


def totals(ref):
    print("direct wall goal credit build eliminate seal kappa alpha")
    print(fmt([WALL, GOAL, CREDIT, *PRICES, KAPPA, ALPHA]))
    print("target net_core_ms replacement_core_ms max_ratio scale80 scale120")
    for goal in (WALL, WALL * 0.97, GOAL):
        print(
            fmt(
                [
                    goal,
                    need(goal),
                    CREDIT - need(goal),
                    ceiling(goal),
                    ceiling(goal, 0.8),
                    ceiling(goal, 1.2),
                ]
            )
        )
        assert isclose(wall(ceiling(goal)), goal)
    # A positive price close to zero is supported by the planner.
    for r in (0.001, 0.5, ceiling(0.97 * WALL), 1.0, 1.25, 3.0):
        check(r)
    unreserved = need(WALL * 0.97, 0.0)
    print(
        "planner induction only net3 ratio3 ns/action3",
        fmt(
            [
                unreserved,
                1 - unreserved / CREDIT,
                (CREDIT - unreserved) * 1e6 / (4 * sum(x["U"] + x["B"] for x in ref)),
            ]
        ),
    )
    print("free_wall", fmt([wall(0)]))
    print("split n m strips bands nonempty thick_area U unit_work lookups events_div_n")
    for name, s in groups():
        data = ref[s]
        n, m, h, b, nw, a, u, z = [
            sum(x[k] for x in data) for k in "n m H B nonempty A U unit_work".split()
        ]
        print(name, n, m, h, b, nw, a, u, z, u + b, fmt([(u + b) / n]))
    # Each event type gets the WHOLE allowance. Rows overlap.
    print("event count_x1 max_3pct_ns/event zero_gain_ns/event")
    values = {k: sum(x[k] for x in ref) for k in ref[0]}
    values["U+B"] = values["U"] + values["B"]
    values["cells16"] = sum((x["n"] + 15) // 16 for x in ref)
    values["dense_rows"] = values["A"] + values["m"]
    for name in ("U+B", "U", "B", "H", "cells16", "dense_rows"):
        count = values[name]
        print(
            name,
            count,
            fmt([(CREDIT - need(0.97 * WALL)) * 1e6 / (4 * count), CREDIT * 1e6 / (4 * count)]),
        )


def score(path, ref):
    """Verified raw paired sample format, with warm-ups retained at the front."""
    data = []
    for i, (s, row) in enumerate(zip(path.read_text().splitlines(), ref, strict=True)):
        j, n, m, h, b, u, served, *samples = map(int, s.split())
        assert i == j and (n, m, h, b, u) == tuple(row[k] for k in ("n", "m", "H", "B", "U"))
        assert served in (0, 1) and len(samples) == 26 and min(samples) > 0
        data.append((served, median(samples[2::2]), median(samples[3::2])))
    print(
        "arm split reached stock_ms trial_ms ratio isolated_wall screen_wall pct_gain pct80 pct120 headroom_ms min_credit_ms"
    )
    for name, s in groups():
        reached, stock, trial = [sum(xs) for xs in zip(*data[s], strict=True)]
        r = trial / stock
        check(r)
        amount = CREDIT * (1 - r) - need(0.97 * WALL)
        effect = [100 * (1 - wall(r, scale) / WALL) for scale in (1, 0.8, 1.2)]
        print(
            path.stem,
            name,
            reached,
            fmt(
                [
                    stock / 1e6,
                    trial / 1e6,
                    r,
                    WALL - KAPPA * (1 - r) * CREDIT,
                    wall(r),
                    *effect,
                    amount,
                ]
            ),
            f"{need(0.97 * WALL) / (1 - r):.6f}" if r < 1 else "infeasible",
        )


if __name__ == "__main__":
    reference = archived()
    totals(reference)
    for f in sys.argv[1:]:
        score(Path(f), reference)
