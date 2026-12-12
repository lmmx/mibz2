"""Measure distinct bytes for a complete FIFO rotation and solve its cut problem."""

import argparse
import csv
import hashlib
from bisect import bisect_right
from itertools import accumulate
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
N = 1724
MIB = 1 << 20
MAX_GROUP = 1_350_000


def require(ok, reason):
    """Do not accept silent changes in contracts or data."""
    if not ok:
        raise ValueError(reason)


def table(path):
    """Parse integer fields of the two independent censuses."""
    with path.open() as src:
        return [{k: int(v) for k, v in row.items()} for row in csv.DictReader(src, delimiter="\t")]


def inputs(blocks):
    """Check the grid and actual source-interval unions against the pinned totals."""
    native = HERE.parent / "prefix-cursor-debt" / "native.tsv"
    require(
        hashlib.sha256(native.read_bytes()).hexdigest()
        == "176594a7281639ed279c1e235c4846916659bcb530ab0dce4da7a42942d64dbf",
        "native pin",
    )
    a, b = table(blocks) * 4, table(native)
    require(len(a) == len(b) == N, "block count")
    expected = dict(
        encoded=838826228,
        out=838800784,
        pool=156415692,
        ops=36091424,
        stops=48116,
        symbols=99917196,
    )
    for k, v in expected.items():
        require(sum(x[k] for x in a) == v, k)
    require(sum(x["end"] - x["start"] for x in b) == 374544032, "bit count")
    for i, (x, y) in enumerate(zip(a, b, strict=True)):
        require(
            (x["block"], y["i"], x["encoded"], x["symbols"])
            == (i % 431, i, y["raw"], y["symbols"]),
            "block alignment",
        )
        require(0 < x["touched"] <= x["pool"] and x["peak"] >= x["out"] + 32, "spans")
    weights = {}
    encoded = [x["encoded"] for x in a]
    weights["output"] = [x["out"] for x in a]
    weights["program"] = [x["out"] + x["touched"] + x["ops"] * 4 + x["stops"] * 8 for x in a]
    weights["full"] = [x["peak"] + x["pool"] + x["ops"] * 4 + x["stops"] * 8 + 96 for x in a]
    for factor, tag in ((1, "mask"), (2, "mask+bits")):
        weights[tag] = [
            cost + factor * ((x["end"] - x["start"] + 7) // 8)
            for cost, x in zip(weights["program"], b, strict=True)
        ]
    return encoded, weights


def grouped(sizes):
    """Use the registered greedy threshold, including the last incomplete group."""
    result = []
    s = 0
    for i, x in enumerate(sizes, 1):
        s += x
        if s >= 450000 or i == len(sizes):
            result.append(i)
            s = 0
    return result


def distances(cuts, values, q):
    """Read every complete q-group window, or the whole input when shorter."""
    prefix = list(accumulate(values, initial=0))
    points = [0, *cuts]
    q = min(len(cuts), q)
    return [prefix[b] - prefix[a] for a, b in zip(points[:-q], points[q:], strict=True)]


def optimum(sizes, values, q, budget, group_cap=MAX_GROUP):
    """Return the coordinatewise furthest feasible cuts, or None if impossible."""
    n = len(sizes)
    require(n == len(values) > 0 and q > 0 and min(sizes) > 0 and min(values) > 0, "dimensions")
    raw = list(accumulate(sizes, initial=0))
    cost = list(accumulate(values, initial=0))
    end = [bisect_right(cost, c + budget) - 1 for c in cost]
    b = [0] * q
    while b[-1] < n:
        j = bisect_right(raw, raw[b[-1]] + group_cap) - 1
        for r in range(q):
            # r subsequent groups need at least r blocks, unless we can
            # reach n before the budget would bind.
            limit = end[b[-q + r]]
            if limit < n:
                j = min(j, limit - r)
        if j <= b[-1]:
            return None
        b.append(j)
    result = b[q:]
    require(
        max(distances(result, values, q)) <= budget
        and max(distances(result, sizes, 1)) <= group_cap,
        "cut certificate",
    )
    return result


def census(sizes, weights, run):
    """Apply the retrospective separation criterion and fixed budget grid."""
    single, agg = list(range(1, N + 1)), grouped(sizes)
    require(len(agg) == 933, "registered group count")
    high = {}
    print("cell\tw\tcharge\twindows\tmin_B\tmedian_B\tmax_B\tabove_20MiB")
    for name, w, cuts in (("C", 9, single), ("P", 9, agg), ("F", 5, agg), ("S", 7, agg)):
        run(name, w, cuts)
        for tag, v in weights.items():
            d = distances(cuts, v, 2 * w)
            over = sum(x > 20 * MIB for x in d)
            print(name, w, tag, len(d), min(d), median(d), max(d), over, sep="\t")
            if tag == "program":
                high[name] = over / len(d)
    print("separated", high["P"] > 0.5 and max(high[k] for k in "CFS") < 0.1)
    print("charge\tbudget_MiB\tgroups\tmax_B\tsaved_handoffs\tretain_half")
    for tag in ("program", "mask", "mask+bits"):
        for mib in (20, 19, 18):
            v = weights[tag]
            cuts = optimum(sizes, v, 18, mib * MIB)
            if not cuts:
                worst = max(distances(single, v, 18))
                print(tag, mib, "infeasible", worst, 0, False, sep="\t")
                continue
            run(f"{tag}-{mib}", 9, cuts)
            saved = N - len(cuts)
            print(
                tag,
                mib,
                len(cuts),
                max(distances(cuts, v, 18)),
                saved,
                2 * saved >= N - len(agg),
                sep="\t",
            )


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("blocks", type=Path)
    ap.add_argument("plans", type=Path)
    args = ap.parse_args()
    with args.plans.open("w") as out:
        census(*inputs(args.blocks), lambda name, w, ends: print(name, w, *ends, file=out))
