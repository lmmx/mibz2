#!/usr/bin/env python3
"""Cross-check the replay CSVs against lane_blocks.csv and print totals."""

import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path

if not __debug__:
    raise SystemExit("Run with assertions enabled")

root = Path(__file__).resolve().parent
policies = ("both_aged", "both")
places = ("plain", "separate", "segment", "direct")
pricing = ("0", "1", "2")
orders = ["spread"] + [f"h{h}s{s}" for h in range(16) for s in range(1, 16, 2)]


def read(path, keys):
    result = {}
    with open(path, newline="") as inp:
        for row in csv.DictReader(inp):
            key = (int(row.pop("block")), *(row.pop(k) for k in keys))
            assert key not in result
            result[key] = {k: int(v) for k, v in row.items()}
    return result


def add(total, key, row):
    total[key].update({k: v for k, v in row.items() if k != "crc"})


refs = read(root / "lane_blocks.csv", ["arm"])
placement = read(sys.argv[1], ["arm", "mode"])
stream = read(sys.argv[2], ["arm", "indexed"])
schedule = read(sys.argv[3], [])
assert len(placement) == 233 * 8 and len(stream) == 233 * 7 and len(schedule) == 233
p, t, a = defaultdict(Counter), defaultdict(Counter), Counter()
for b in range(1, 234):
    plain = stream[b, "plain", "0"]
    order = schedule[b,]
    assert order["crc"] == plain["crc"] and plain["dispatch"] == order["m"] == plain["m"]
    assert order["cold"] == (order["m"] + 15) // 16
    least = min(order[k] for k in orders)
    assert order["cold"] <= order["floor"] <= least
    a.update({k: v for k, v in order.items() if k != "crc"})
    a["oracle"] += least
    for arm in policies:
        ref = refs[b, arm]
        assert plain["crc"] == ref["crc"]
        assert plain["m"] == ref["m"] and plain["n"] == ref["n"]
        for mode in places:
            x = placement[b, arm, mode]
            assert x["crc"] == ref["crc"] and x["n"] == ref["n"]
            assert x["jobs"] == ref["jumps"] and x["hole_bytes"] == ref["bytes"]
            assert x["earlier"] + ref["later_jobs"] == x["jobs"]
            assert (
                x["walk_credit"]
                == ref["base_mixed"] + ref["base_dict"] - ref["mixed"] - ref["dict"]
            )
            assert x["placement"] == x["reads"] + x["alloc"] + x["log"]
            add(p, (arm, mode), x)
    for arm in ("plain", *policies):
        kinds = ["0"] if arm == "plain" else pricing
        for price in kinds:
            y = stream[b, arm, price]
            assert (
                y["crc"] == plain["crc"] == refs[b, "both"]["crc"]
                and y["decoded"] == plain["decoded"]
            )
            assert y["m"] == plain["m"] and y["n"] == plain["n"]
            assert y["control"] <= 144 and y["chunks"] * 4096 + y["tails"] + y["bytes"] == y["n"]
            assert y["total"] == sum(
                y[k] for k in ("edge", "dict", "write", "assemble", "map", "log", "flags", "offers")
            )
            if arm != "plain":
                r = refs[b, arm]
                assert all(y[k] == r[k] for k in ("bytes", "pub", "probes"))
                assert y["jobs"] == r["jumps"] and y["dispatch"] == r["m"] - r["gross"] + r["jumps"]
            add(t, (arm, price), y)
            t[arm, price]["blocks_lower"] += y["total"] < plain["total"]

print("Placement    mode       fills     extra   extra_with_scan   moves   pieces")
for (arm, mode), x in p.items():
    base = p[arm, "plain"]
    extra = x["placement"] - base["placement"]
    print(
        f"{arm:12} {mode:9} {x['placement']:8} {extra:9} {extra + x['scan'] - base['scan']:17}"
        f" {x['moves']:7} {x['pieces']:8}"
    )

print("\nStream       index      fills     extra    lower   slices     <=16      <=4")
for (arm, price), x in t.items():
    delta = x["total"] - t["plain", "0"]["total"]
    print(
        f"{arm:12} {price:5} {x['total']:10} {delta:9} {x['blocks_lower']:8}"
        f" {x['slices']:8} {x['short16']:8} {x['tiny']:8}"
    )

print("\nSchedule")
for k in (
    "cold",
    "floor",
    "h0s1",
    "spread",
    min(orders, key=a.get),
    max(orders, key=a.get),
    "oracle",
):
    print(f"{k:8} {a[k]:9}  {a['h0s1'] - a[k]:9} below stock")

layouts = read(sys.argv[4], ["dict_shift", "storage_shift"])
assert len(layouts) == 233 * 9
print("\nNo-skip layout      edge       dict    storage     total    lower")
for d in ("0", "341", "683"):
    for s in ("0", "341", "683"):
        x = Counter()
        for b in range(1, 234):
            y = layouts[b, d, s]
            base = stream[b, "plain", "0"]
            assert y["crc"] == base["crc"]
            assert y["total"] == y["edge"] + y["dict"] + y["storage"]
            if d == s == "0":
                assert all(y[k] == base[k] for k in ("edge", "dict", "total"))
            x.update(y)
            x["lower"] += y["total"] < base["total"]
        print(
            f"{d:>4} {s:>4}    {x['edge']:9} {x['dict']:10} {x['storage']:10}"
            f" {x['total']:9} {x['lower']:8}"
        )
