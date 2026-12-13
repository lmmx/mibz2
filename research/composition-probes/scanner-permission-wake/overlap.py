"""Descriptive decomposition only. The original decision stays in readback.py."""

import json
import math
from pathlib import Path
from statistics import correlation, median
import sys

rows = [json.loads(r) for r in (Path(sys.argv[1]) / "runs.jsonl").read_text().splitlines()]


def gm(values):
    return math.exp(sum(map(math.log, values)) / len(values))


def ratio(pair, field):
    t, w = pair
    return t[field] / w[field]


def overlap(pair):
    return ratio(pair, "wall") / ratio(pair, "cpu")


def describe(pairs):
    tw = [ratio(p, "wall") for p in pairs]
    tc = [ratio(p, "cpu") for p in pairs]
    o = [overlap(p) for p in pairs]
    assert math.isclose(gm(tw), gm(tc)*gm(o))
    c = correlation(list(map(math.log, tw)), list(map(math.log, tc)))
    print(len(pairs), "wall CPU occupancy wins r", *(round(gm(x), 4) for x in [tw, tc, o]),
          sum(x > 1 for x in o), round(c, 3))


all_pairs = []
for t in [1, 2, 4, 8, 10, 12, 16, 20]:
    pairs = []
    for i in range(10):
        a = [r for r in rows if r["round"] == i and r["threads"] == t and r["arm"] != "lbzip2"]
        assert len(a) == 2
        a.sort(key=lambda r: r["arm"], reverse=True)
        assert a[0]["arm"].startswith("mibz2@") and a[1]["arm"] == "mibz2"
        if t > 10:
            for r in a:
                assert r["cpus"] == "all" and not r.get("held_spinner")
                assert set(r["observed_threads"].split()) == {"ab", "sampler", "mibz2-read", "mibz2-scan",
                                                              *(f"mibz2-{j}" for j in range(8))}
        pairs.append(a)
    print(t, end=" ")
    describe(pairs)
    if t > 10:
        all_pairs.extend(pairs)
        print("Wall advantage ms", *(round((a["wall"]-b["wall"])*1000, 2) for a, b in pairs))
        print("Occupancy ratio", *(round(overlap(p), 3) for p in pairs))
        for j in (0, 1):
            v = [p[j] for p in pairs]
            print("Take" if j == 0 else "Wake", "median CPU/wall", round(median(r["cpu"]/r["wall"] for r in v), 3),
                  "max runq ms", round(max(r["runq_s"] for r in v)*1e3, 1))
print("Same route", end=" ")
describe(all_pairs)
for take_first in [True, False]:
    z = [p for p in all_pairs if (rows.index(p[0]) < rows.index(p[1])) == take_first]
    print("Take first" if take_first else "Wake first", end=" ")
    describe(z)
print("Within-round geometric means, 12/16/20 requested")
for i in range(10):
    z = [p for p in all_pairs if p[0]["round"] == i]
    print(i, *(round(gm([ratio(p, k) for p in z]), 4) for k in ("wall", "cpu")),
          round(gm([overlap(p) for p in z]), 4))
losses = [(t, w) for t, w in all_pairs if w["wall"] > t["wall"]]
print("Wake later", len(losses), "also more CPU", sum(w["cpu"] > t["cpu"] for t, w in losses))
for i in [2, 5]:
    t, w = next(p for p in all_pairs if p[0]["round"] == i and p[0]["threads"] == 20)
    print("20 round", i, "Wake minus Take, ms wall and CPU",
          *(round(1000*(w[k]-t[k]), 2) for k in ("wall", "cpu")))
