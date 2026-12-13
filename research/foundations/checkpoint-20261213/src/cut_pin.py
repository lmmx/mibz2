"""Apply the two-colour communication index to withheld decisions of one copy.
This uses no FFT or linear algebra library. Direct rank-two checks on each cut.
"""

from cut_rank import Components, rank2
from weave import instances, pairs
from collections import Counter
import csv, random, statistics


def stats(a, red):
    w = [(x - 1) // 2 for x in a.order[1:]]
    m = a.m
    assert len(w) == 2 * m
    t = Components(w, red)
    r = t.rank(2)
    q = t.rank(3)
    q1 = t.rank(1009)
    mask = sum(1 << x for x in red)
    assert r == rank2(a.g[i] & ~mask for i in red)
    return [len(red), m - len(red), len(t.edge) // 2, len(t.r), len(t.b), r, q, q1]


def sweep(cap):
    seed = random.Random(439870)
    path = f"results/cut_{cap}.csv"
    with open(path, "w") as out:
        t = csv.writer(out)
        t.writerow(
            [
                "block",
                "selection",
                "red",
                "blue",
                "changes",
                "red_components",
                "blue_components",
                "binary",
                "three",
                "p1009",
            ]
        )
        sums = {}
        for a in instances(cap):
            m = a.m
            x = [a.pos[j] for j in a.head]
            y = [a.pos[j] for j in a.tail]
            controls = list(range(m))
            h = m // 2
            sample = seed.sample(controls, h)
            for name, red in [
                ("first", controls[:h]),
                ("random", sample),
                ("alternating", controls[::2]),
                ("first_head", sorted(controls, key=x.__getitem__)[:h]),
                ("midpoint", sorted(controls, key=lambda i: x[i] + y[i])[:h]),
                ("distance", sorted(controls, key=a.b.__getitem__)[:h]),
            ]:
                z = stats(a, set(red))
                t.writerow([a.k, name] + z)
                sums.setdefault(name, []).append(z)
    for n, v in sums.items():
        a = [sum(x) for x in zip(*v)]
        b = [z[5] / min(z[:2]) for z in v]
        print(
            cap,
            n,
            *a,
            "fraction",
            round(sum(z[5] for z in v) / sum(min(z[:2]) for z in v), 6),
            "min median max",
            *(round(x, 4) for x in (min(b), statistics.median(b), max(b))),
        )


if __name__ == "__main__":
    sweep(96)
    sweep(0)
