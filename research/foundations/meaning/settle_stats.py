"""Compare against D's independently archived costs and summarize the additional store charges."""

import csv, gzip, sys
from statistics import median


def grid(fn):
    with gzip.open(fn, "rt") as f:
        return {
            (int(r["block"]), int(r["k"]), int(r["mode"])): r
            for r in csv.DictReader(f, delimiter="\t")
        }


def describe(a):
    a = sorted(a)
    return f"{sum(a)} {a[0]} {median(a)} {a[int(0.95 * len(a))]} {a[-1]}"


def report(path, control):
    with open(path) as f:
        rows = [
            {k: int(v) for k, v in r.items()} for r in csv.DictReader(f, delimiter=" ")
        ]
    assert len(rows) == 431 * 6
    keys = set()
    for r in rows:
        key = r["block"], r["k"], r["over"]
        keys.add(key)
        d = control[key]
        for x, y in [
            ("m", "visits"),
            ("start", "lead"),
            ("easy", "lazy"),
            ("all", "eager"),
        ]:
            assert r[x] == int(d[y]), (r, d)
        assert r["easy"] <= r["relax"] <= r["opt"] <= r["every"]
        assert r["opt_extra"] == r["repair"] + r["scalar"]
    assert len(keys) == len(rows)
    print(path, len(rows), "compared all D leads. Sum min median p95 max for 233 large")
    for k in (1, 2, 4):
        for op in (0, 1):
            s = [r for r in rows if r["k"] == k and r["over"] == op]
            a = [r for r in s if r["m"] >= 100000]
            assert (
                len(a) == 233
                and sum(r["m"] for r in s) == 71778529
                and sum(r["F"] for r in s) == 6717577
            )
            print("k", k, "over", op)
            for j in (
                "start",
                "easy",
                "all",
                "every",
                "relax",
                "opt",
                "extra",
                "opt_extra",
                "repair",
                "scalar",
                "peak",
                "bound",
                "rounds",
            ):
                print(j, describe([v[j] for v in a]))
            for i, j in [
                ("opt", "easy"),
                ("opt", "relax"),
                ("every", "opt"),
                ("all", "opt"),
            ]:
                print(
                    i,
                    "-",
                    j,
                    describe([v[i] - v[j] for v in a]),
                    "equal",
                    sum(v[i] == v[j] for v in a),
                )
            print(
                "totals",
                *(
                    f"{key}={sum(r[key] for r in s)}"
                    for key in (
                        "all",
                        "easy",
                        "every",
                        "opt",
                        "extra",
                        "repair",
                        "scalar",
                        "opt_extra",
                        "reused",
                    )
                ),
            )
            if k > 1:
                shares = [
                    (v["all"] - v["opt"]) / (v["all"] - v["easy"])
                    for v in a
                    if v["all"] > v["easy"]
                ]
                print(
                    "fraction of gap closed",
                    len(shares),
                    "median",
                    round(median(shares), 6),
                    "min",
                    round(min(shares), 6),
                )
                print(
                    "equal all blocks",
                    sum(r["easy"] == r["opt"] for r in s),
                    sum(r["relax"] == r["opt"] for r in s),
                )


if __name__ == "__main__":
    d = grid(sys.argv[1])
    for x in sys.argv[2:]:
        report(x, d)
