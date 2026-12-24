"""Score bench-settled-front-ranks-i9's rows by the rule in README.md."""

import collections
import math
import sys

# 97.5% points of Student's t for 11 and 15 degrees of freedom (12 and 16 rounds)
T = {11: 2.201, 15: 2.131}
ROUNDS = {("x1", "decode", "1"): 12, ("text", "decode", "1"): 12}
CELLS = [
    ("x4", "pool", "10"),
    ("distinct", "pool", "10"),
    ("x4", "stream-default", "10"),
    ("x4", "stream-default", "4"),
    ("x1", "decode", "1"),
    ("text", "pool", "10"),
    ("text", "decode", "1"),
]
PRIMARY = CELLS[:2]


def ratios(lines):
    """Paired on/off wall ratios with 95% t intervals, for every build and cell."""
    wall = collections.defaultdict(dict)
    for line in lines:
        f = line.split()
        if len(f) == 8 and f[2] == "row":
            build, corpus, _, route, threads, rnd, arm, w = f
            wall[build, corpus, route, threads][int(rnd), int(arm)] = float(w)
    out = {}
    for build in ("default", "jcc32"):
        for cell in CELLS:
            rows, n = wall[(build, *cell)], ROUNDS.get(cell, 16)
            if len(rows) != 2 * n:
                raise ValueError(f"{build} {cell}: {len(rows)} rows, not {2 * n}")
            x = [math.log(rows[r, 1] / rows[r, 0]) for r in range(n)]
            m = sum(x) / n
            h = T[n - 1] * math.sqrt(sum((v - m) ** 2 for v in x) / (n - 1) / n)
            out[(build, *cell)] = (math.exp(m), math.exp(m - h), math.exp(m + h))
    return out


def verdict(r):
    """The rule in README.md, applied to `ratios`' result."""
    prim = [r[(b, *c)] for b in ("default", "jcc32") for c in PRIMARY]
    text = r["default", "text", "pool", "10"]
    if any(p[1] > 1 for p in prim) or not any(p[2] < 1 for p in prim):
        return "STOP"
    if all(p[2] < 0.98 for p in prim):
        return "PURSUE" if text[1] <= 1.0 or text[0] <= 1.015 else "PURSUE AFTER TEXT REPAIR"
    return "SMALL GAIN"


def self_test():
    """Each verdict from made-up rows, and a missing row refused."""

    def rows(gain, text=1.0):
        for b in ("default", "jcc32"):
            for c in CELLS:
                for k in range(ROUNDS.get(c, 16)):
                    g = (
                        gain
                        if c[1] == "pool" and c[0] != "text"
                        else text
                        if c[0] == "text"
                        else 1.0
                    )
                    noise = 1 + 0.002 * (k % 3)
                    yield f"{b} {c[0]} row {c[1]} {c[2]} {k} 0 0.100000"
                    yield f"{b} {c[0]} row {c[1]} {c[2]} {k} 1 {0.1 * g * noise:.6f}"

    assert verdict(ratios(rows(0.95))) == "PURSUE"
    assert verdict(ratios(rows(0.95, 1.05))) == "PURSUE AFTER TEXT REPAIR"
    assert verdict(ratios(rows(0.985))) == "SMALL GAIN"
    assert verdict(ratios(rows(1.0))) == "STOP"
    try:
        ratios(list(rows(0.95))[:-1])
    except ValueError:
        return
    raise AssertionError("a missing row was scored")


if __name__ == "__main__":
    if sys.argv[1] == "--self-test":
        self_test()
        sys.exit()
    with open(sys.argv[1]) as f:
        got = ratios(f)
    for k, (g, lo, hi) in got.items():
        print(f"{k[0]:8} {k[1]:9} {k[2]:15} {k[3]:>2} threads  {g:.4f} [{lo:.4f}, {hi:.4f}]")
    print("VERDICT", verdict(got))
