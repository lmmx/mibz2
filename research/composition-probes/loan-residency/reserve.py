"""Bound the value of knowing exact count sites in a fixed byte-admission model."""

import argparse
from pathlib import Path

from cuts import MIB, distances, grouped, inputs, require, table
from permissions import exposure, optimal


def price(blocks, proposals):
    """Use the unclassified pool sizes and the last-column histogram only."""
    sizes, weights = inputs(blocks)
    a, b = table(blocks), table(proposals)
    bills = {"exact": weights["full"], "count": [], "weighted": []}
    for row, c in zip(a, b, strict=True):
        require(all(row[k] == c[k] for k in ("block", "encoded", "pool")), "program alignment")
        require(c["exact"] in (-1, row["out"]), "certificate")
        q = c["candidates"]
        require(row["stops"] <= q and row["ops"] <= c["before_ops"] + q, "program bound")
        require(c["encoded"] - c["zeros"] <= row["out"] <= row["peak"] - 32, "negative correction")
        require(
            row["peak"] <= c["encoded"] + 32 + c["positive"] <= c["encoded"] + 32 + 254 * q,
            "positive correction",
        )
        pre = c["encoded"] + 32 + c["pool"] + 4 * c["before_ops"] + 96 + 12 * q
        bills["count"].append(pre + 254 * q)
        bills["weighted"].append(pre + c["positive"])
    for k in ("count", "weighted"):
        bills[k] *= 4
        require(all(x <= y for x, y in zip(bills["exact"], bills[k], strict=True)), "reservation")
    for k in ["runs", "queries", "candidates", "zeros", "positive"]:
        print("per_copy", k, sum(x[k] for x in b))
    print("per_copy", "peak_extra", sum(x["peak"] - 32 - x["encoded"] for x in a))
    print("per_copy", "output_over_encoded_blocks", sum(x["out"] > x["encoded"] for x in a))
    print("per_copy", "peak_over_encoded_blocks", sum(x["peak"] > 32 + x["encoded"] for x in a))
    print("per_copy", "certified_blocks", sum(x["exact"] >= 0 for x in b))
    print("per_copy", "extra_queries", sum(x["extra_queries"] for x in b))
    print("per_copy", "certified_bytes", sum(max(0, x["exact"]) for x in b))
    return grouped(sizes), bills


def compare(groups, bills, out):
    """The offline optimizer is an admission oracle, not a runtime estimator."""
    require(len(groups) == 933, "registered groups")
    print("MiB tariff total_B extra_B permissions retained_pct within_1pct actual_max_B")
    actual = distances(groups, bills["exact"], 1)
    for mib in (20, 19, 18):
        for tag, cost in bills.items():
            v = distances(groups, cost, 1)
            p = optimal(v, 9, mib * MIB)
            require(p is not None, "no admission schedule")
            if tag == "exact":
                best = sum(p)
            high = max(exposure(actual, 9, p))
            require(sum(p) <= best and high <= mib * MIB, "oracle dominance")
            print(
                mib,
                tag,
                sum(v),
                sum(v) - sum(actual),
                sum(p),
                f"{100 * sum(p) / best:.3f}",
                sum(p) * 100 >= best * 99,
                high,
            )
            print(f"reserve-{tag}-{mib}", 9, "@" + "".join(map(str, p)), *groups, file=out)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("blocks", type=Path)
    ap.add_argument("proposals", type=Path)
    ap.add_argument("schedules", type=Path)
    args = ap.parse_args()
    with args.schedules.open("w") as out:
        compare(*price(args.blocks, args.proposals), out)
