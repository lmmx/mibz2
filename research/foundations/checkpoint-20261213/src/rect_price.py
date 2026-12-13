"""Exact leading-pivot coverage and an advice tradeoff, with integer weights."""

from pathlib import Path
import numpy as np
import json, sys


def read(path):
    return np.array([int(x) for x in open(path)], np.int64)


def main(root, tag):
    p = read(root / f"rect{tag}.pivots")
    d = json.load(open(root / "rect270.json"))
    s = np.unique(np.r_[d["L"], read(root / f"rect{tag}.shifts")])
    assert np.all(np.diff(p) > 0) and p[0] >= 0 and p[-1] < 8 * (d["R"] - d["L"])
    assert s[0] >= 0
    n = (int(s[-1]) + d["R"] - d["L"]) * 8
    assert n <= (899981 * 8)

    def hist(shifts):
        a = np.zeros(n, np.int32)
        for t in shifts:
            a[p + 8 * t] += 1
        assert a.sum() == len(p) * len(shifts)
        return a

    counts = hist(s[:-1])
    print(
        "origins",
        len(s),
        "min",
        s[0],
        "max",
        s[-1],
        "minimum bits",
        int(len(s) - 1).bit_length(),
    )
    print(
        "pivots",
        len(p),
        "first",
        p[0],
        "last",
        p[-1],
        "by bit",
        *np.bincount(p % 8, minlength=8),
    )
    print(
        "mixed leading bound",
        np.count_nonzero(counts),
        "of",
        899981 * 8,
        "fixed output bits",
    )
    print("per bit", *np.count_nonzero(counts.reshape(-1, 8), axis=0))
    print("minimum 64-bit paid results", int(np.count_nonzero(counts) + 63) // 64)
    print("advice bound")
    counts = hist(s)
    scale = 1 << 27
    wt = np.r_[0, scale // np.arange(1, int(counts.max()) + 1, dtype=np.int64)]
    cost = np.sort(np.array([wt[counts[p + 8 * t]].sum() for t in s]))
    print(
        "all",
        np.count_nonzero(counts),
        "peak multiplicity",
        counts.max(),
        "weight loss",
        np.count_nonzero(counts) - cost.sum() / scale,
    )
    for b in range(int(len(s) - 1).bit_length() + 1):
        r = max(len(s) - (1 << b), 0)
        h = int(cost[:r].sum())
        cover = (h + scale - 1) // scale
        lower = int(np.count_nonzero(counts)) - len(p) * (len(s) - r)
        if r:
            lower = max(lower, len(p) + r - 1)
        print(b, r, cover, max(lower, cover))


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else "270")
