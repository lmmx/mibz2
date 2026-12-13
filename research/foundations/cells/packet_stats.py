"""Sender and receiver charged sequentially. Repeated balanced paired samples."""

import csv, sys
from statistics import median


def summary(x):
    y = sorted(x)
    return " ".join(f"{z:.5f}" for z in (median(y), y[2], y[-3]))


def sample(path):
    data = list(csv.DictReader(open(path), delimiter=" "))
    arms = set(r["arm"] for r in data)
    size = len(arms)
    rounds = [
        {v["arm"]: v for v in data[i : i + size]} for i in range(size, len(data), size)
    ]
    assert all(len(r) == size for r in rounds)

    def prices(r):
        t, a, b, c, d, f = [
            int(r[q + "_ns"]) / 1e6
            for q in ("wall", "build", "walk", "table", "spell", "front")
        ]
        return dict(
            wall=t,
            sender=t - c - d - f,
            build=a,
            tiles=b,
            header=t - a - b - c - d - f,
            consumer=c + d + f,
            dict=c,
            spell=d,
            front=f,
        )

    baseline = [prices(s["N"]) for s in rounds]
    print(
        path,
        "".join(v["arm"] for v in data),
        len(rounds),
        "rounds, median third third-last",
    )
    for arm in sorted(arms):
        a = [prices(s[arm]) for s in rounds]
        for c in a[0]:
            if arm == "N" and c not in ["wall", "sender", "consumer"]:
                continue
            ratios = (
                summary([v[c] / b[c] for v, b in zip(a, baseline)])
                if c in ("wall", "sender", "consumer")
                else ""
            )
            print(arm, c, "ms", summary([z[c] for z in a]), ratios)
        if arm != "N":
            print(
                "added consumer",
                summary([v["consumer"] - b["consumer"] for v, b in zip(a, baseline)]),
            )
            print(
                "break-even fraction",
                summary(
                    [
                        (b["sender"] - v["sender"]) / (v["consumer"] - b["consumer"])
                        for v, b in zip(a, baseline)
                    ]
                ),
            )
    print("hash", set(r["hash"] for r in data))


if __name__ == "__main__":
    for path in sys.argv[1:]:
        sample(path)
