"""Audit the four timing variants and the two placement experiments."""

import csv, statistics as st, sys
from collections import Counter, defaultdict


def read(x):
    with open(x) as f:
        return [
            {k: v if k == "mode" else int(v) for k, v in w.items()}
            for w in csv.DictReader(f, delimiter=" ")
        ]


powers = 1, 2, 4, 8, 16


def measure(path):
    a = read(path)
    modes = "VTXS"
    z = {(r["block"], r["k"], r["round"], r["mode"]): r for r in a}
    assert len(z) == len(a) == 431 * 4 * 5 * 9
    print("timed and warm trials", len(z))
    clock = defaultdict(float)
    for k in powers:
        for b in range(431):
            positions = Counter()
            previous = Counter()
            for i in range(8):
                words = sorted([z[b, k, i, v] for v in modes], key=lambda r: r["pos"])
                positions.update((w["mode"], w["pos"]) for w in words)
                previous.update(
                    (u["mode"], v["mode"]) for u, v in zip(words, words[1:])
                )
            assert list(positions.values()) == [2] * 16
            assert list(previous.values()) == [2] * 12
        for i in range(-1, 8):
            for v in modes:
                rows = [z[b, k, i, v] for b in range(431)]
                assert (
                    sum(w["bytes"] for w in rows) == 209700196
                    and sum(w["visits"] for w in rows) == 71778529
                )
                for field in ("cpu", "wall", "ctor"):
                    clock[field, k, i, v] = sum(w[field] for w in rows) / 1e6
        for field in ("cpu", "wall"):
            print(field, "K", k)

            def get(v):
                return [clock[field, k, i, v] for i in range(8)]

            for v in modes:
                cost = clock["ctor", k, 0, v]
                print(
                    v,
                    "setup",
                    round(cost, 2) if v != "T" else "n/a",
                    "ms",
                    round(st.median(get(v)), 2),
                    "rounds",
                    *[round(x, 2) for x in get(v)],
                )
            for x, y in ["XT", "XV", "SX", "SV", "TV"]:
                R = sorted(a / b for a, b in zip(get(x), get(y)))
                print(
                    x + "/" + y,
                    "med 2nd 7th wins",
                    *[round(v, 5) for v in (st.median(R), R[1], R[6])],
                    sum(t < 1 for t in R),
                )
            print()
    for v in modes:
        print(
            v,
            "cpu median across powers",
            *[
                round(st.median(clock["cpu", k, i, v] for i in range(8)), 2)
                for k in powers
            ],
        )


def checks(a, b):
    t = read(a)
    for p, k, h in sorted(set((v["p"], v["k"], v["h"]) for v in t)):
        z = [v for v in t if (v["p"], v["k"], v["h"]) == (p, k, h)]
        assert len(z) == 431 and sum(v["m"] for v in z) == 71778529
        print(
            "p k h",
            p,
            k,
            h,
            "totals and maxima",
            *(
                f"{j}={sum(w[j] for w in z)}/{max(w[j] for w in z)}"
                for j in ("excess", "moves", "retries", "reads", "pages", "lines")
            ),
        )
    z = read(b)
    assert len(z) == 431 and sum(v["m"] for v in z) == 71778529
    print(
        "scale, totals and maxima",
        *((key, sum(w[key] for w in z), max(w[key] for w in z)) for key in z[0]),
    )
    print("narrow failed", sum(w["narrowviolations"] > 0 for w in z))


if __name__ == "__main__":
    if len(sys.argv) == 2:
        measure(sys.argv[1])
    else:
        checks(*sys.argv[1:])
