"""Compare every replay bill with the archived overlap control."""

from collections import defaultdict
import csv
import gzip
from statistics import median
import sys


def rows(f):
    for row in csv.DictReader(f, delimiter="\t"):
        yield {k: int(v) for k, v in row.items()}


with gzip.open(sys.argv[1], "rt") as f:
    controls = {(r["block"], r["k"]): r for r in rows(f) if r["mode"] == 1}
assert len(controls) == 1293
by = defaultdict(list)
with open(sys.argv[2]) as f:
    for r in rows(f):
        i, k, g, limit = (r[x] for x in ("i", "k", "group", "limit"))
        ctrl = controls[i, k]
        assert g in (1, 2, 4, 8, 16) and limit in (0, 4096)
        assert all(r[x] == ctrl[x] for x in ("visits", "lazy", "eager"))
        assert r["lead"] >= r["lazy"]
        assert r["bytes"] == 4*g*r["patches"]
        assert r["missing"] >= r["patches"] >= r["near"]
        assert r["missing"] <= r["patches"]*g
        if g == 16 or k == 1:
            assert r["lead"] == r["eager"] and not r["patches"]
        by[k, g, limit].append(r)
assert len(by) == 27
print("k g first median worst patches added_pct bytes initial_missing peak_pending near_patches median_visit saved_pct meets")
for (k, g, limit), a in by.items():
    assert [r["i"] for r in a] == list(range(431))
    assert sum(r["visits"] for r in a) == 71778529
    assert sum(r["lines"] for r in a) == 6717577
    big = [r for r in a if r["visits"] >= 100000]
    assert len(big) == 233

    def mid(j):
        return median(r[j] for r in big)

    patches = sum(r["patches"] for r in a)
    issued = 4*sum(r["lines"] for r in a)
    gap = mid("eager") - mid("lazy")
    recovered = mid("eager") - mid("lead")
    share = 100*recovered/gap if gap else 0
    passes = 2*recovered >= gap and 8*patches <= issued and k == 2
    print(k, g, limit or "all", mid("lead"), max(r["lead"] for r in a), patches,
          round(100*patches/issued, 4), sum(r["bytes"] for r in a),
          sum(r["missing"] for r in a), max(r["peak"] for r in a), mid("near"), mid("at"),
          round(share, 4), "yes" if passes else "no" if k == 2 else "-")

print("later restriction k g blocks_with_changed_lead low_delta high_delta")
for k in (2, 4):
    for g in (8, 4, 2, 1):
        delta = [y["lead"] - x["lead"] for x, y in zip(by[k, g, 0], by[k, g, 4096], strict=True)]
        print(k, g, sum(n != 0 for n in delta), min(delta), max(delta))
half = [r for r in by[2, 8, 4096] if r["visits"] >= 100000]
print("square half 4096 large",
      "improved", sum(r["lead"] < r["eager"] for r in half),
      "halfway", sum(2*r["lead"] <= r["eager"] + r["lazy"] for r in half),
      "by peak", sum(r["near"] for r in half), "out of", sum(r["patches"] for r in half))
