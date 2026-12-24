"""Aggregate the structural counts, checking both marker choices on each block."""

import csv, sys

assert __debug__
with open(sys.argv[1]) as f:
    rows = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f)]
assert len(rows) == 466
for j in range(233):
    a, b = rows[2 * j : 2 * j + 2]
    assert a["block"] == b["block"] == j and a["crc"] == b["crc"] and a["n"] == b["n"]
    assert a["sep"] == 58 and b["sep"] == 44
for t in rows:
    assert t["entries"] <= t["r"] and t["leaf_count"] <= t["entries"]
    assert t["steps"] == t["terminals"] + t["lookups"] - 1
    assert t["direct"] <= t["direct_visits"] <= t["m"]
    assert t["store"] == t["pool_bytes"] + t["bytes"] - t["direct_bytes"]
    assert t["m"] <= 65536 and t["terminals"] <= 16384
w = csv.writer(sys.stdout, lineterminator="\n")
w.writerow(["measure", "colon", "comma"])
for key in rows[0]:
    if key in ("block", "crc", "sep"):
        continue
    fn = (
        max
        if key in ("maxjump", "maxdepth", "peak", "tree_bytes", "chart_bytes", "build_bytes")
        else sum
    )
    w.writerow([key] + [fn(r[key] for r in rows[p::2]) for p in range(2)])
for key in ("r", "m", "terminals", "bytes", "pool_bytes", "store", "entries", "compiled_bytes"):
    w.writerow(["largest_" + key] + [max(r[key] for r in rows[p::2]) for p in range(2)])
