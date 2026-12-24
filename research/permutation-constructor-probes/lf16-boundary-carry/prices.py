"""Read one paired stage panel and reconstruct the charges, in ms and bytes."""

import csv
import math
from pathlib import Path
import statistics as stats
import sys


def data(path):
    """Load one immutable tab-separated result file."""
    with path.open() as f:
        return [
            {k: (v if k in ("input", "arm") else int(v)) for k, v in row.items()}
            for row in csv.DictReader(f, delimiter="\t")
        ]


def ratio(xs, ys):
    """Paired geometric ratio and a two-sided 95% t interval."""
    logs = [math.log(x / y) for x, y in zip(xs, ys, strict=True)]
    assert len(logs) == 5
    mid = stats.mean(logs)
    width = 2.776445 * stats.stdev(logs) / math.sqrt(len(logs))
    return tuple(math.exp(i) for i in [mid, mid - width, mid + width])


def report(where, variant):
    """Print all charges and apply the frozen screen."""
    panel = data(where / (variant + ".tsv"))
    blocks = data(where / (variant + "-blocks.tsv"))
    arms = ["base", "dynamic"] + ([] if variant == "oracle" else [variant])
    checks = []
    for name in ["text", "wiki", "pattern"]:

        def group(rows, arm):
            return [r for r in rows if r["input"] == name and r["arm"] == arm]

        def vals(arm, what):
            rows = group(panel, arm)
            assert [r["round"] for r in rows] == list(range(5))
            if what == "t":
                return [r["ticks"] * 10 for r in rows]
            if what == "ce":
                return [(r["c"] + r["e"]) / 1e6 for r in rows]
            return [r[what] / 1e6 for r in rows]

        def med(a, k):
            return stats.median(vals(a, k))

        keys = ["c", "e", "ce", "cw", "ew", "t", "wall"]
        ref = [r for r in group(blocks, "base") if r["round"] == 0]
        tiles = sum((b["rows"] + 32767) // 32768 for b in ref)
        n = sum(b["rows"] for b in ref)
        records = sum(b["records"] for b in ref)
        print(name, "blocks rows records tiles", len(ref), n, records, tiles)
        for arm in arms:
            eligible = group(blocks, arm)
            buffers = [max(r[k] for r in eligible) for k in ["tt", "lf16", "seg", "out"]]
            print(
                " ",
                arm,
                "median C E CE Cwall Ewall Tcpu Twall ms",
                *(round(med(arm, k), 3) for k in keys),
                "capacities",
                *buffers,
                "median RSS KiB",
                stats.median(b["rss"] for b in group(panel, arm)),
            )
            for other in arms[: arms.index(arm)]:
                for key in ["c", "e", "ce"]:
                    m, lo, hi = ratio(vals(arm, key), vals(other, key))
                    print(f"   vs {other} {key} {m:.4f} [{lo:.4f}, {hi:.4f}]")
        # Price the whole term, keeping the pairing for the actual tests.
        c0, e0, t = [med("base", k) for k in ("c", "e", "t")]
        prior = "dynamic" if variant == "oracle" else variant
        e = med(prior, "e")
        retained = max(b["tt"] for b in group(blocks, prior))
        storage = max(b["lf16"] for b in group(blocks, prior))
        assert storage == 2162688
        # 32 KiB covers the full histogram, all cursor, seam and prefix
        # arrays together. Segment and output capacities reported separately.
        cut = 1 - (storage + retained + 32768) * len(ref) / (4 * n)
        extra = (0.50 * records + 3 * 512 * tiles + 5 * 126 * (tiles - len(ref))) / 1e6
        cost = c0 + extra if variant == "oracle" else med(prior, "c")
        delta = cost + e - c0 - e0
        print(
            "  Cmax(0%,5% serial) C deltaCE cut",
            *(round(x, 4) for x in [c0 + e0 - e, c0 + e0 - e - 0.05 * t, cost, delta, cut]),
        )
        joint = (cost + e) / (c0 + e0)
        if variant != "oracle":
            joint = ratio(vals(variant, "ce"), vals("base", "ce"))[0]
        print(f"  joint {joint:.5f}")
        if name == "text":
            print(f"  pressure sensitivity {90 - delta:.4f} ms, 33 required")
            checks.append(90 - delta >= 33)
        if name != "pattern":
            checks.extend([cut >= 0.30, joint <= 1.15])
            if variant != "oracle":
                checks.append(ratio(vals(variant, "ce"), vals("dynamic", "ce"))[0] <= 1)
                m, _, hi = ratio(vals(variant, "c"), vals("dynamic", "c"))
                print("  matched faster builder", m <= 0.90 and hi < 1)
    print("joint screen", all(checks), checks)


if __name__ == "__main__":
    report(Path(sys.argv[1]), sys.argv[2])
