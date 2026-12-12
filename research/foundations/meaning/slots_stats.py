"""Check the time-dependent tables against recorded static costs and both replay orders."""

import sys, csv, statistics
from settle_stats import grid, describe


def read(path):
    with open(path) as f:
        return [
            {k: int(v) for k, v in row.items()}
            for row in csv.DictReader(f, delimiter=" ")
        ]


def main(costs, early, bound):
    ref = grid(costs)
    a, b = read(early), read(bound)
    assert len(a) == len(b) == 431 * 6
    seen = set()
    for w, v in zip(a, b):
        key = v["block"], v["k"], v["over"]
        seen.add(key)
        r = ref[key]
        for x, y in [
            ("m", "visits"),
            ("finish", "finish"),
            ("easy", "lazy"),
            ("peak", "pending"),
        ]:
            assert v[x] == int(r[y])
        assert v["easy"] <= v["floor"] <= v["opt"] <= v["basic"]
        assert v["conflict"] <= v["changed"] <= v["aliases"] <= v["booked"]
        for j in v:
            if j in ["bpeak", "opeak"]:
                assert v[j] <= w[j]
            else:
                assert v[j] == w[j]
        v["bwide"] = w["bpeak"]
        v["owide"] = w["opeak"]
    assert len(seen) == len(a)
    print(
        "Matched bases and traces",
        len(seen),
        ". Sum min median p95 max large, then totals ×1.",
    )
    for k in [1, 2, 4]:
        for mode in [0, 1]:
            s = [v for v in b if v["k"] == k and v["over"] == mode]
            large = [v for v in s if v["m"] >= 100000]
            assert len(large) == 233 and sum(v["m"] for v in s) == 71778529
            print("k", k, "over", mode)
            for x in [
                "easy",
                "floor",
                "basic",
                "opt",
                "bwide",
                "bpeak",
                "owide",
                "opeak",
                "peak",
                "newpeak",
                "penalty",
                "conflict",
            ]:
                print(x, describe([v[x] for v in large]))
            for x, y in [
                ("floor", "easy"),
                ("opt", "floor"),
                ("opt", "easy"),
                ("basic", "easy"),
                ("newpeak", "peak"),
            ]:
                print(x, y, describe([v[x] - v[y] for v in large]))
            print(
                "changed blocks",
                sum(v["conflict"] > 0 for v in s),
                "finish changed",
                sum(v["penalty"] > 0 for v in s),
            )
            print(
                "full totals",
                *(
                    f"{x}={sum(v[x] for v in s)}"
                    for x in (
                        "F",
                        "booked",
                        "aliases",
                        "changed",
                        "displaced",
                        "penalty",
                        "conflict",
                        "extra",
                        "opt_extra",
                        "bqueries",
                        "oqueries",
                        "bsteps",
                        "osteps",
                        "ofront",
                    )
                ),
            )
            print(
                "full maxima",
                *(
                    f"{x}={max(v[x] for v in s)}"
                    for x in ("basic", "opt", "bpeak", "opeak", "peak", "newpeak")
                ),
            )


if __name__ == "__main__":
    main(*sys.argv[1:])
