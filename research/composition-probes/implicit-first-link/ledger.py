"""A visit and an emission can disappear independently. Price both."""

from dataclasses import dataclass
from math import isclose
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "fenced-prefix-links"))
import cost as c


@dataclass(frozen=True)
class Mix:
    m: int
    e: int
    j: int

    def credit(self, rate=c.RATES[0], fused=0):
        """fused is the fraction of H tails also avoiding a second emission."""
        return (self.e * rate + self.j * (c.CHASE + fused * (rate - c.CHASE))) / self.m

    def slack(self, ratio=1.0, target=0.97 * c.WALL, rate=c.RATES[0], fused=0, price=c.WIRE):
        """Maximum further charges in ns per physical row, at the named wall target."""
        return self.credit(rate, fused) - price * (ratio - 1) - c.need(target)

    def check(self, ratio):
        """Delegate actual stage composition to the reconciled planner too."""
        v = (self.e + self.j) / self.m
        w = self.e / self.m
        trial = c.P.predict(
            c.plan.IdeaSpec(
                name="adjacent readout",
                price_deltas={
                    "chase_or_walk": f"{1 - v}x",
                    "spelling": f"{1 - w * c.WEIGHT['spelling']['weights']['m']}x",
                },
                extra_ms_x1=(ratio - 1) * c.WIRE * c.M / 4,
                chase_l2_curvature=False,
            ),
            c.DIRECT,
        )
        ns = self.credit() - (ratio - 1) * c.WIRE
        assert isclose(trial["delta"]["wall_pct"], 100 * (c.wall(ns) / c.WALL - 1), abs_tol=1e-7)
        assert isclose(self.credit(fused=1), c.RATES[0] * v)


def census():
    # #4005 checked both panels and exact direct admission. Check every
    # observed field against that join, including AA band and dictionary counts.
    ref = c.census()["B"]
    lines = (HERE / "oracle.txt").read_text().splitlines()
    assert len(lines) == 4 * len(ref)
    out = {k: [] for k in "ABC"}
    for index, row in enumerate(ref):
        title, idx, *fields = lines[4 * index].split()
        fields = list(map(int, fields))
        assert title == "m" and int(idx) == index and fields == row[0]
        m, _, size, bits, _ = fields
        for i, tag in enumerate(out, 1):
            k, *xs = lines[4 * index + i].split()
            idx, slots, ok, e, j, q, h, a, b, d, l = map(int, xs)
            assert k == tag and idx == index and slots <= 4096
            assert ok == (2 * (size + slots) + 1 < (2 ** (32 - bits) - 1))
            assert 0 <= e <= q - h and 0 <= j <= h <= q <= m and e + j <= m - 96
            assert 0 <= d <= min(a, b) and a + b - d <= j and l <= min(e, j - b)
            if not ok:
                assert not (e + j + q + h)
            out[k].append((fields, ok, e, j, q, h, a, b, d, l))
    for line in (HERE / "tables.txt").read_text().splitlines():
        tag, e, j, q, h, _, _ = line.split()
        assert list(map(int, [e, j, q, h])) == [
            sum(row[i] for row in out[tag][:117]) for i in range(2, 6)
        ]
    return out


def split(rows):
    for name, s in c.splits():
        part = rows[s]
        counts = [sum(row[i] for row in part) for i in range(1, 10)]
        mix = Mix(sum(row[0][0] for row in part), *counts[1:3])
        yield name, s, counts, mix


def free(data):
    print(
        "base_ms target_ms M wire chase spell need3 need10",
        c.fmt(
            [c.WALL, c.GOAL, c.M, c.WIRE, c.CHASE, c.SPELL, c.need(0.97 * c.WALL), c.need(c.GOAL)]
        ),
    )
    print(
        "table split m active E J Q H prefixNL suffixNL bothNL compoundSuffix visits emits D% E% slack3(fused actual fixed117 pair) maxRatio slack10"
    )
    for tag, rows in data.items():
        for name, _, counts, x in split(rows):
            x.check(1.0)
            print(
                tag,
                name,
                x.m,
                *counts,
                x.m - x.e - x.j,
                x.m - x.e,
                c.fmt(
                    [
                        100 * (x.e + x.j) / x.m,
                        100 * x.e / x.m,
                        x.slack(fused=1),
                        *[x.slack(rate=r) for r in c.RATES],
                        1 + x.slack() / c.WIRE,
                        x.slack(target=c.GOAL),
                    ]
                ),
            )


def paid(rows, path):
    pairs = []
    for i, (line, row) in enumerate(zip(path.read_text().splitlines(), rows, strict=True)):
        idx, *xs = map(int, line.split())
        assert idx == i and xs[:5] == row[0] and xs[5:9] == list(row[2:6])
        assert len(xs) == 33 and min(xs[9:]) > 0
        pairs.append((median(xs[9::2]), median(xs[10::2])))
    print(
        "build split base_ms candidate_ms ratio extra/m slack3(fused actual fixed117 pair old294 old453) residual_core_ms wall_if_rest_free min_fused_fraction"
    )
    for name, s, _, x in split(rows):
        b, t = [sum(l) / 1e6 for l in zip(*pairs[s], strict=True)]
        r = t / b
        x.check(r)
        extra = (r - 1) * c.WIRE
        print(
            path.stem,
            name,
            c.fmt(
                [
                    b,
                    t,
                    r,
                    extra,
                    x.slack(r, fused=1),
                    *[x.slack(r, rate=p) for p in c.RATES],
                    x.slack(r, price=0.294),
                    x.slack(r, price=0.453),
                    x.slack(r) * c.M,
                    c.wall(x.credit() - extra),
                    max(0, -x.slack(r) / (x.credit(fused=1) - x.credit())),
                ]
            ),
        )


if __name__ == "__main__":
    data = census()
    free(data)
    for path in sys.argv[1:]:
        paid(data["B"], Path(path))
