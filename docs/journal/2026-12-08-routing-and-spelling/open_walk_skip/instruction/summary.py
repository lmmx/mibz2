#!/usr/bin/env python3
"""Check all blocks, job counts and controls. Aggregate dynamic instruction counts."""

from collections import Counter
import csv
from pathlib import Path
import sys

if not __debug__:
    raise SystemExit("Assertions required")
here = Path(__file__).resolve().parent
ref = {}
with (here.parent / "packed_offer.csv").open() as f:
    for row in csv.DictReader(f):
        if row["arm"] == "both":
            del row["arm"]
            ref[int(row.pop("block"))] = {k: int(v) for k, v in row.items()}
assert len(ref) == 233
arms = ("plain", "book", "live", "tape")


def check(file, inline):
    t = {k: Counter() for k in arms}
    with open(file, newline="") as f:
        inp = iter(csv.DictReader(f))
        for block, r in ref.items():
            group = {}
            for name in arms:
                row = next(inp)
                assert row.pop("arm") == name and int(row.pop("block")) == block
                x = {k: int(v) for k, v in row.items()}
                group[name] = x
                assert x.pop("crc") == r["crc"] and x["m"] == r["m"]
                active = name in ("live", "tape")
                assert x["dispatch"] == (r["dispatch"] if active else r["m"])
                assert x["jobs"] == x["jump_calls"] == (r["jobs"] if active else 0)
                if name == "live":
                    assert x["pub"] == r["pub"]
                assert x["publish_calls"] == (0 if inline else x["pub"])
                assert (
                    sum(x[k] for k in ("change", "publish", "jump", "flush", "spill")) <= x["walk"]
                )
                assert x["feed"] + x["consume"] <= x["assembly"]
                x["common"] = x["walk"] + x["assembly"]
                x["paid"] = x["common"] + x["setup"] + x["restore"]
                for k in ("walk", "common", "paid"):
                    x[k + "_wins"] = int(x[k] < group["plain"][k])
                t[name].update(x)
            assert group["plain"]["assembly"] == group["book"]["assembly"]
            assert group["tape"]["assembly"] == group["live"]["assembly"]
            assert group["book"]["setup"] == group["live"]["setup"]
        assert next(inp, None) is None
    a, b, l, o = (t[n] for n in arms)
    print("Inline" if inline else "Outlined")
    for n in arms:
        x = t[n]
        print(n, "walk/dispatch", round(x["walk"] / x["dispatch"], 4), dict(x))
    for k in ("walk", "common", "paid"):
        # The same accepted control run with and without taking jumps.
        delta = l[k] - a[k]
        overhead = b[k] - a[k]
        gross = b[k] - l[k]
        print(
            k,
            f"live delta {delta:+} ({100 * delta / a[k]:+.2f}%), disabled excess {overhead},"
            f" gross {gross}, half-gross test {2 * overhead < gross},"
            f" cheaper than plain {delta < 0}",
        )
    d = l["dispatch"]
    print("per live dispatch, cuts and recovery free")
    print(
        "walk credit",
        (a["walk"] - o["walk"]) / d,
        "slices",
        (o["assembly"] - a["assembly"]) / d,
        "net room",
        (a["common"] - o["common"]) / d,
        "decision cost",
        (l["walk"] - o["walk"]) / d,
    )
    for k in ("change", "publish", "jump", "feed", "consume"):
        calls = l[k + "_calls"]
        if calls:
            print(k, "per call", round(l[k] / calls, 4), "per dispatch", round(l[k] / d, 4))
    return t


base = check(sys.argv[1], False)
if len(sys.argv) == 3:
    sensitivity = check(sys.argv[2], True)
    for n in arms:
        for k in ("m", "dispatch", "jobs", "pub"):
            assert base[n][k] == sensitivity[n][k]
