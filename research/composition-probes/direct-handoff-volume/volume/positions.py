#!/usr/bin/env python3
"""Check plan recurrence and a dimensionless price constraint using order only."""

from bisect import bisect_left
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path
from statistics import median
import sys

import gates as g
from gates import dispatch as m, check

HERE = Path(__file__).parent
W, X, H, L = "wikidata", "wikidata-x4", "held-256", "wikidata-distinct"
SHAPES = m.SHAPES


def blocked(root):
    """Reconstruct exactly the previously counted occupied and missing places."""
    old = set((HERE / "gates.txt").read_text().splitlines())
    templates = {}
    for label, d, rows, jobs in g.cases(root):
        _, _, name, request = label.split()
        logical = [(v["bit"], v["end"], *[v[k] for k in check.LOGICAL]) for v in rows]
        assert templates.setdefault(name, logical) == logical
        states, blocks, marks, peak = g.walk(jobs, d, 4 * d, list(map(check.payload, rows)))

        def prior(tag, items):
            assert " ".join(map(str, (tag, label, *items))) in old

        prior("states", [peak, *[states[k] for k in g.PHASES]])
        for tag in ("early", "late"):
            s = g.summarize(blocks, rows, d, tag)
            prior("fronts", [tag, *[s[k] for k in g.SUMMARY]])
        for tag, mark in marks.items():
            prior("checkpoint", [tag, *mark])
        hits = {}
        for i, (tag, _, e, v, seen, pending, _) in blocks.items():
            if tag != "early" or seen == 0:
                continue
            assert i < len(jobs) - 4 * d and jobs[i].published == e
            others = sum(j.published < e for j in jobs[i + 1 : i + 4 * d])
            assert others == pending and others >= 3 * d + v
            hits[i] = (v == d - 1, pending)
        yield label, name, int(request), d, rows, jobs, hits
    assert [v[2:] for v in templates[X]] == [v[2:] for v in templates[W]] * 4
    assert [v[2:] for v in templates[H]] == [v[2:] for v in templates[L][: len(templates[H])]]


def predictors(data, d, n):
    """Rank all eligible Programs, including those which never block."""
    mask = [i for i in range(n - 4 * d) if int(data[i]["is_open"])]
    k = (len(mask) + 3) // 4
    return mask, k


def select(data, prices, d):
    """Two top quarters with exact comparison of ratios and tie break by position."""
    n = len(prices)
    mask, k = predictors(data, d, n)
    cost = [x[0] for x in prices]

    def relative(i):
        return Fraction(cost[i], sum(cost[i + 1 : i + 4 * d]))

    return tuple(
        set(sorted(mask, key=score, reverse=True)[:k]) for score in (cost.__getitem__, relative)
    )


def enclosed(jobs, i, window):
    """All complete service intervals between a single issue and its publication."""
    hit = jobs[i]
    work = []
    for k in range(max(0, i - window), min(len(jobs), i + window)):
        j = jobs[k]
        for t, (start, stop, w) in enumerate(
            ((j.assigned, j.published, j.planner), (j.pickup, j.returned, j.finisher))
        ):
            if hit.assigned < start and stop < hit.published:
                assert w != hit.planner and ((k > i) if not t else k < i)
                work.append((start, stop, k, t, w))
    return sorted(work, key=lambda x: x[1])


def chain(work, prices):
    """Return the maximum price of jobs wholly ordered inside the observed plan."""
    ends = []
    closed = [0]
    quadratic = []
    totals = Counter()
    for u, v, i, t, w in work:
        p = prices[i][t]
        totals[w] += p
        # A chain ending before the new interval, or skip the interval.
        k = bisect_left(ends, u)
        closed.append(max(closed[-1], closed[k] + p))
        # Independent longest path, requiring the job to be last.
        quadratic.append(
            p + max((x for x, y in zip(quadratic, ends, strict=True) if y < u), default=0)
        )
        ends.append(v)
    assert closed[-1] == max(quadratic)
    assert max(totals.values()) <= closed[-1] <= sum(totals.values())
    return closed[-1]


def review(root):
    """Read only observed mutex order. Neither a wall model nor a source modification."""
    old, cm, table = m.sources()
    prices = {s: m.prices(old, cm, table, s) for s in SHAPES}
    counts = defaultdict(Counter)
    relative = defaultdict(list)
    occurrence = defaultdict(Counter)
    held = defaultdict(Counter)
    decisions = Counter()

    def decision(name, ok):
        decisions["met" if ok else "miss"] += 1
        print("condition", name, ok)

    print(
        "fronts layout arm file request gates sole program small_other large_other minimum_followers"
    )
    print("locations set events positions most sum_top10")
    print("ranking set events abs_hit relative_hit both either")
    print("pressure set shape n min median max gt1 gt2")
    for label, name, request, d, rows, jobs, hits in blocked(root):
        other = [i for i in hits if rows[i]["route"] != "program"]
        large = [i for i in other if rows[i]["pre"] > 4096]
        body = len(hits) - len(other)
        sole = sum(z for z, _ in hits.values())
        print(
            "fronts",
            label,
            len(hits),
            sole,
            body,
            len(other) - len(large),
            len(large),
            min((p for _, p in hits.values()), default="-"),
        )
        if name in (L, H) and request == 10:
            held[name].update(large)
            counts[name]["other"] += len(other)
            counts[name]["large"] += len(large)
            for i in large:
                counts[name][rows[i]["route"]] += 1
            continue
        if name not in (W, X) or d == 1:
            continue
        repetition = 4 if name == X else 1
        data = old * repetition
        for block, r in zip(data, rows, strict=True):
            assert int(block["out_bytes"]) == r["len"] and 2 * int(block["m"]) == r["tape"]
            assert int(block["is_open"]) == int(r["route"] == "program")
        a, b = select(data, prices["priced"] * repetition, d)
        for i, (only, ready) in hits.items():
            work = enclosed(jobs, i, 4 * d)
            assert sum(t == 0 for _, _, _, t, _ in work) == ready
            ratios = {
                s: Fraction(chain(work, y * repetition), y[i % m.N][0]) for s, y in prices.items()
            }
            sets = [name]
            if name == X:
                sets += ["sole" if only else "others"]
            for sample in sets:
                occurrence[sample][i % m.N] += 1
                t = counts[sample]
                t["all"] += 1
                t["abs"] += i in a
                t["relative"] += i in b
                t["both"] += i in (a & b)
                t["either"] += i in (a | b)
                for s, num in ratios.items():
                    relative[sample, s].append(num)
    for name, n in [(H, 11), (L, 38)]:
        c = counts[name]
        assert c["other"] == n
        print(
            "large",
            name,
            n,
            c["large"],
            "runs",
            c["runs"],
            "literal",
            c["literal"],
            "distinct",
            len(held[name]),
        )
        decision(name + "_large", 10 * c["large"] >= 9 * n)
    repeated = sum(v > 1 for v in held[L].values())
    common = held[H].keys() & held[L].keys()
    print(
        "recurring",
        repeated,
        "common_positions",
        len(common),
        "held_events",
        sum(held[H][i] for i in common),
        "long_events",
        sum(held[L][i] for i in common),
    )
    decision("recurring", repeated >= 3)
    assert counts[X]["all"] == 233 and counts["sole"]["all"] == 28
    for sample, tally in occurrence.items():
        t = counts[sample]
        print(
            "locations",
            sample,
            t["all"],
            len(tally),
            max(tally.values()),
            sum(v for _, v in tally.most_common(10)),
        )
        print("ranking", sample, *(t[k] for k in ("all", "abs", "relative", "both", "either")))
    decision("spread", 40 <= len(occurrence[X]) <= 165)
    decision("price", 100 * counts[X]["abs"] > 35 * counts[X]["all"])
    decision("relative", counts[X]["relative"] > counts[X]["abs"])
    for (sample, shape), xs in relative.items():
        hi = sum(x > 1 for x in xs)
        more = sum(x > 2 for x in xs)
        print(
            "pressure",
            sample,
            shape,
            len(xs),
            *(f"{float(f(xs)):.6f}" for f in (min, median, max)),
            hi,
            more,
        )
        if sample == X:
            decision(shape + "_one", 100 * hi > (90 if shape == "priced" else 75) * len(xs))
            if shape == "priced":
                decision("priced_two", 2 * more >= len(xs))
    decision(
        "sole_higher", median(relative["sole", "priced"]) > median(relative["others", "priced"])
    )
    print("decisions", *decisions.items())


if __name__ == "__main__":
    assert __debug__
    review(Path(sys.argv[1]))
