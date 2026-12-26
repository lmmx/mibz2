#!/usr/bin/env python3
"""What a fixed mean saving would buy in the old queue. This does not time decoding."""

import argparse
from contextlib import redirect_stdout
import csv
from dataclasses import dataclass
from hashlib import sha256
import io
from itertools import product
from pathlib import Path
from statistics import median
from unittest.mock import patch

import dispatch as d

WORK = 2_767_500
WALL = 4 * WORK // 10
ALIGNED = "jcc32-U-diagnostic"
PARTIAL = "726d5ab33dcfe995e58ce20b5b126cde74b1e78a8ece681922ef284f4c750cea"
OLD = (d.HERE / "dispatch.txt").read_text()


def apportion(weights):
    """Allocate an integer number of worker-ns, rounding down even for negative savings."""
    total = sum(weights.values())
    assert total > 0
    parts = [divmod(WORK * weights.get(i, 0), total) for i in range(d.N)]
    plan = [q for q, r in parts]
    extra = WORK - sum(plan)
    order = sorted(weights, key=lambda i: (-parts[i][1], i))
    assert 0 <= extra < len(order)
    for i in order[:extra]:
        assert parts[i][1] > 0
        plan[i] += 1
    assert sum(plan) == WORK
    for i, amount in enumerate(plan):
        assert abs(amount * total - WORK * weights.get(i, 0)) < total
    return tuple(plan)


def vectors(table, scratch):
    """Check block identity and compare each aggregate to the original unpartitioned profile."""
    assert apportion({0: -1, 1: 3})[:2] == (-WORK // 2, 3 * WORK // 2)
    probe = apportion(dict.fromkeys([6, 5, 4, 3, 2, 1, 0], 1))
    assert probe[:7] == tuple(WORK // 7 + (i < WORK % 7) for i in range(7))
    raw = table.read_bytes().splitlines(keepends=True)
    batch = raw[:1] + [l for l in raw if l.startswith(b"wikidata\t")]
    assert sha256(b"".join(batch)).hexdigest() == PARTIAL
    rows = list(csv.DictReader([l.decode() for l in batch], delimiter="\t"))
    source = (scratch / "out/blocks-default/wikidata-base").read_text().splitlines()
    full = {int(r["block"]): r for r in csv.DictReader(source, delimiter=" ") if r["ranks"] == "1"}
    assert len(rows) == 2 * len(full) == 464
    control = (d.HERE / "results-S/counts.txt").read_text().splitlines()
    credit = {"flat": dict.fromkeys(full, 1)}
    for layout in ("default", "jcc32"):
        records = [r for r in rows if r["layout"] == layout]
        assert [int(r["block"]) for r in records] == list(full)
        for r in records:
            peer = full[int(r["block"])]
            assert all(r[k] == peer[k] for k in ("route", "links", "bands", "aa", "baseline_keys"))
        start = control.index(f"pair {layout} wikidata Ir Bc Bcm Bi Bim")
        for j, arm in enumerate(("base", "s"), 1):
            old = control[start + j].split()
            assert old[:2] == [arm, "events"]
            diff = [
                int(n) - sum(int(r[arm + "_" + field]) for r in records)
                for n, field in zip(old[2:7], "Ir Bc Bcm Bi Bim".split(), strict=True)
            ]
            assert diff == [0, 0, int(layout == "jcc32" and arm == "s"), 0, 0]
            print("old_minus_split", layout, arm, *diff)
        for field, penalty in (("Ir", 0), ("U", 12)):
            label = ALIGNED if (layout, field) == ("jcc32", "U") else layout + "-" + field
            credit[label] = {
                int(r["block"]): int(r["base_Ir"])
                - int(r["s_Ir"])
                + penalty * (int(r["base_Bcm"]) - int(r["s_Bcm"]))
                for r in records
            }
    allocations = {key: apportion(w) for key, w in credit.items()}
    for k, v in allocations.items():
        amounts = [v[i] for i in full]
        print(
            "vector",
            k,
            sum(credit[k].values()),
            sum(v),
            min(amounts),
            median(amounts),
            max(amounts),
        )
    return allocations, credit[ALIGNED]


@dataclass(frozen=True)
class Saving:
    """Control less intervention, in wall ns and three worker-ns components."""

    wall: int
    early: int
    plans: int
    drains: int

    def idle(self):
        """Total reduction in unoccupied capacity."""
        return self.early + self.plans + self.drains


def compare(jobs, t, saving):
    """Use the same number of places on each side of a pair and check both occupancy identities."""
    assert len(jobs) % d.N == 0
    repeats = len(jobs) // d.N
    changes = saving * repeats
    after = [(p - g, f, n) for (p, f, n), g in zip(jobs, changes, strict=True)]
    assert all(p > 0 for p, f, n in after)
    z = d.replay(after, t.w)
    g = Saving(t.end - z.end, t.early - z.early, t.plans - z.plans, t.drains - z.drains)
    assert g.wall * t.w == WORK * repeats + g.idle()
    if t.w == 1:
        assert g.wall == WORK * repeats
    return g


def test(label, condition):
    """Keep failed predictions in the transcript."""
    print("decision", label, "met" if condition else "miss")


def deterministic(rows, cm, tbl, allocations):
    """Require every line of the old shape grid and repeat its requested-width cap."""
    print(
        "grid shape copies req W vector wall_ns early_worker_ns plan_worker_ns drain_worker_ns idle_worker_ns"
    )
    cells = {}
    for shape, copies, request in product(d.SHAPES, (1, 4), (1, 8, 10, 20)):
        jobs = d.prices(rows, cm, tbl, shape) * copies
        t = d.replay(jobs, min(10, request))
        line = io.StringIO()
        with redirect_stdout(line):
            d.line(shape, copies, request, t.w, *t.row())
        assert OLD.count(line.getvalue()) == 1
        for key, vector in allocations.items():
            g = compare(jobs, t, vector)
            if request == 20:
                assert cells[shape, copies, 10, key] == g
            print(
                "grid",
                shape,
                copies,
                request,
                t.w,
                key,
                g.wall,
                g.early,
                g.plans,
                g.drains,
                g.idle(),
            )
            cells[shape, copies, request, key] = g
    for key in allocations:
        g = cells["priced", 4, 10, key]
        test(key + " priced_near", abs(g.wall - WALL) <= 300000)
        test(key + " no_early", g.early == 0)
    for scope, keys in (("matched", set(allocations) - {ALIGNED}), ("diagnostic", {ALIGNED})):
        large = [cells[k, 4, 10, v].wall for k, v in product(d.SHAPES, keys)]
        small = [cells[k, 1, w, v].wall for k, w, v in product(d.SHAPES, (8, 10), keys)]
        print(
            "ranges",
            scope,
            "x4",
            min(large),
            max(large),
            "x1",
            min(small),
            max(small),
            "x1_losses",
            sum(s < 0 for s in small),
        )
        test(scope + " all_x4_gain", min(large) > 0)
        test(scope + " some_x4_far", max(abs(v - WALL) for v in large) > 200000)
        test(scope + " some_x1_loss", min(small) < 0)


def scenarios(jobs, rows, baseline):
    """Use the previous stress routine unchanged. Record its exact input lists and outcomes."""
    cases = []
    original = d.replay

    def remember(items, places):
        t = original(items, places)
        cases.append((items, t))
        return t

    log = io.StringIO()
    with patch.object(d, "replay", remember), redirect_stdout(log):
        d.stress(jobs, rows, baseline)
    assert OLD.count(log.getvalue()) == 1 and len(cases) == 64 + 2 * 932
    print("reference grid and complete stress summary matched")
    yield "jitter", list(range(64)), cases[:64]
    opened = [i for i, row in enumerate(rows * 4) if int(row["is_open"])]
    for j, pulse in enumerate((2, 5)):
        group = cases[64 + j * 932 : 64 + (j + 1) * 932]
        for i, (altered, t) in zip(opened, group, strict=True):
            expected = jobs.copy()
            p, f, n = expected[i]
            expected[i] = (p + pulse * 1_000_000, f, n)
            assert altered == expected
        yield f"pulse{pulse}", opened, group


def stressed(jobs, rows, baseline, allocations):
    """Index all comparisons so that outliers are attached to particular cases."""
    groups = scenarios(jobs, rows, baseline)
    print("paired type vector n min p05 median p95 max last losses ties far first_min first_max")
    for name, indices, group in groups:
        for key, vector in allocations.items():
            jitter = name == "jitter"
            if not jitter and "-U" not in key:
                continue
            pairs = [compare(items, t, vector) for items, t in group]
            savings = [g.wall for g in pairs]
            n = len(savings)
            seq = sorted(savings)
            lo, hi = (seq[(n * p + 99) // 100 - 1] for p in (5, 95))
            center = median(seq)
            far = sum(abs(v - WALL) >= 300000 for v in savings)
            label = name + " " + key
            print(
                "paired",
                label,
                n,
                seq[0],
                lo,
                center,
                hi,
                seq[-1],
                savings[-1],
                sum(v < 0 for v in savings),
                savings.count(0),
                far,
                indices[savings.index(seq[0])],
                indices[savings.index(seq[-1])],
            )
            # Retain the sign and the three individual contributions for every loss and endpoint.
            for i, g in zip(indices, pairs, strict=True):
                if i == indices[-1] or g.wall <= 0 or g.wall in (seq[0], seq[-1]):
                    print("case", label, i, g.wall, g.early, g.plans, g.drains)
            if jitter:
                test(label + " center", abs(center - WALL) <= 100000)
                test(label + " no_loss", seq[0] >= 0)
                test(label + " spread", hi - lo > 400000)
            else:
                test(label + " center", center > 0 and abs(center - WALL) <= 300000)
                test(label + " far", far > 0)
                test(label + " last", savings[-1] > 0)


def branch_sensitivity(jobs, baseline, original, weights):
    """Place a single additional trial miss on each possible plan in turn, retaining ties."""
    ref = compare(jobs, baseline, original)
    distinct = {}
    for i in weights:
        alternate = weights.copy()
        alternate[i] -= 12
        v = apportion(alternate)
        distinct.setdefault(v, []).append(i)
    assert sum(len(ids) for ids in distinct.values()) == 232
    plan_change = end_change = 0
    for v, ids in distinct.items():
        plan = [(i, b - a) for i, (a, b) in enumerate(zip(original, v, strict=True)) if a != b]
        move = compare(jobs, baseline, v).wall - ref.wall
        print(
            "extra_miss",
            ",".join(map(str, ids)),
            "saving_change_ns",
            move,
            "diff",
            *(f"{i}={x:+}" for i, x in plan),
        )
        plan_change = max(plan_change, max([abs(n) for _, n in plan] or [0]))
        end_change = max(end_change, abs(move))
    print(
        "vectors",
        len(distinct),
        "same",
        len(distinct.get(original, [])),
        "max_plan_wall_ns",
        plan_change,
        end_change,
    )
    test("max_plan", plan_change <= 2)
    test("max_wall", end_change < 1000)


def main():
    """Check work conservation before scoring the registered sensitivities."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scratch", type=Path)
    parser.add_argument("--table", type=Path, default=d.HERE / "results-S/paired.tsv")
    args = parser.parse_args()
    assert __debug__ and WALL == 1_107_000
    rows, cm, tbl = d.sources()
    d.read_contract(args.scratch, rows)
    allocations, weights = vectors(args.table, args.scratch)
    deterministic(rows, cm, tbl, allocations)
    jobs = d.prices(rows, cm, tbl, "priced") * 4
    baseline = d.replay(jobs, 10)
    assert baseline.early == 0
    branch_sensitivity(jobs, baseline, allocations[ALIGNED], weights)
    stressed(jobs, rows, baseline, allocations)


if __name__ == "__main__":
    main()
