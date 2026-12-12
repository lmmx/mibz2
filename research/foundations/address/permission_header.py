"""Cross-check D's loan charges. Full tests need the two published tables."""

import sys
import csv
from pathlib import Path
from collections import defaultdict

path = Path(sys.argv[1])
sys.path.insert(0, str(path))
from cuts import grouped, distances, table
from permissions import exposure, optimal

first = table(path / "blocks.tsv")
second = table(path / "extent.tsv")
with open(sys.argv[2]) as f:
    own = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f)]
g = grouped([r["encoded"] for r in first] * 4)
assert g == [i + 1 for i, r in enumerate(own * 4) if r["large"] or i == 1723]
assert len(g) == 933
v = defaultdict(list)
for a, b, c in zip(first, second, own, strict=True):
    assert a["block"] == b["block"] == c["id"]
    assert a["encoded"] == b["encoded"] == c["raw"]
    assert a["pool"] == b["pool"] and a["out"] == c["bytes"]
    base = b["pool"] + 96 + 4 * b["before_ops"]
    n = c["raw"]
    m = 901120 if c["large"] else 4096
    v["exact"].append(a["peak"] + a["pool"] + 4 * a["ops"] + 8 * a["stops"] + 96)
    v["weighted"].append(base + n + 32 + 12 * b["candidates"] + b["positive"])
    v["count"].append(base + n + 32 + (12 + 254) * b["candidates"])
    v["alloc"].append(base + m)
    v["plus"].append(base + m + c["large"] * 4096)
    for p in (4096, 2048, 1024):
        v[str(p)].append(base + n + 32 + p)
    k = c["id"]
    if c["large"]:
        tail = (
            own[k + 1]
            if k + 1 < len(own)
            and own[k + 1]["stream"] == c["stream"]
            and not own[k + 1]["large"]
            else {}
        )
        u = n + tail.get("raw", 0) - 900000 + 255
        t = n + tail.get("bytes", 0) - 900000 + 255
        # Within either predictor no actual site is supplied. Audit its promise below.
        v["next_raw"].append(base + n + 32 + 12 * u + 255)
        v["next_short"].append(base + n + 32 + 12 * t + 255)
        assert c["bytes"] + tail.get("bytes", 0) == 900000
        right = first[k + 1]["stops"] if tail else 0
        assert a["stops"] + right <= u and a["stops"] <= t
    else:
        assert a["stops"] + a["out"] - n <= 255
        v["next_raw"].append(base + n + 32 + 12 * (n // 5) + 255)
        v["next_short"].append(base + n + 32 + 12 * (n // 5) + 255)

exact = distances(g, v["exact"] * 4, 1)
opt = {}
for name, l in v.items():
    misses = [b - a for a, b in zip(l, v["exact"]) if b > a]
    print(
        name,
        "misses/431",
        len(misses),
        "max",
        max(misses, default=0),
        "sum",
        sum(misses),
    )
    if misses:
        continue
    prices = distances(g, l * 4, 1)
    print("extra_B_x4", sum(prices) - sum(exact))
    for n in (20, 19, 18):
        b = n * (1 << 20)
        p = optimal(prices, 9, b)
        assert max(exposure(exact, 9, p)) <= b
        if name == "exact":
            opt[n] = p
            assert sum(p) == {20: 787, 19: 695, 18: 605}[n]
        print(
            n,
            "MiB",
            sum(p),
            "differences",
            sum(i != j for i, j in zip(p, opt[n])),
            "actual peak",
            max(exposure(exact, 9, p)),
        )
