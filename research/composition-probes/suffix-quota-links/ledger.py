"""One charge for a removed short command across prospective 0.5.35 designs.

The release planner's spelling residual is a WARM CONTRIBUTION, not
itself a measured cost per *dispensable* short command. Allocate the
short and LONG controls directly and leave any discrepancy with the
existing release profile fixed. No change to the intercept. A full
conditional tape test can replace the prospective short saving by the
ratio of differential work to an all-short control on the same site.
"""

from pathlib import Path
from statistics import median
from math import isclose
import random
import re
import sys

HERE = Path(__file__).resolve().parent
PREV = HERE.parent / "fenced-prefix-links"
sys.path.insert(0, str(PREV))
import cost as c

FREQ = c.P.ghz_10t
EVIDENCE = HERE.parents[1] / "explorations/long-visit-residual/pmu-i9/readback/extras.txt"
CYC = list(map(float, re.findall(r"short code (\d+\.\d+) cycles", EVIDENCE.read_text())))
assert CYC == [2.98, 3.02, 3.01] and FREQ == 4.881
SHORT = 3.00 / FREQ
LONG = c.P.rp["long_visit"]["ns_1t"] * c.P.rp["long_visit"]["ghz"] / FREQ
PAGE = c.MS["spelling"] * c.WEIGHT["spelling"]["weights"]["out_bytes_all"]
WARM = c.MS["spelling"] - PAGE
TARGET = 0.97 * c.WALL
NEED = c.need(TARGET)


def inputs(path):
    """Check that no observed block is missing or out of order."""
    for j, line in enumerate(path.read_text().splitlines()):
        x = list(map(int, line.split()))
        assert x[0] == j
        yield x


def counts():
    """Align both observations with the production cost panel."""
    prev = c.census()["C"]
    rows = []
    for a, b, old in zip(
        inputs(HERE / "oracle.txt"), inputs(HERE / "writer.txt"), prev, strict=True
    ):
        assert a[1:6] == old[0]
        i, m, bands, dict_size, bits, mark, slots, d, q, cold, at_anchor, stored = a[:12]
        assert slots == 11575 and slots + dict_size <= (2 ** (32 - bits) - 1)
        path, h = a[12:20], a[20:]
        assert len(path) == 8 and len(h) == 9 and sum(h) == m - d
        assert sum(j * n for j, n in enumerate(h)) + h[0] == m
        assert path == sorted(path, reverse=True) and path[5:] == [0] * 3 and not sum(h[7:])
        assert sum(path[::2]) - sum(path[1::2]) == d
        assert path[0] - path[1] <= d <= path[0] <= q <= m - h[0]
        assert 0 <= at_anchor <= d <= stored and 0 <= cold <= d
        assert (
            len(b) == 12
            and b[:4] == [i, m, d, m - d]
            and b[7] + slots == b[8] <= 2 ** (32 - bits) - 1
        )
        assert 0 < d < b[4] <= m and b[4] >= m - h[0] and b[5] >= b[6]
        assert b[9] <= b[8] and b[11] == 0
        rows.append((a, b))
    assert sum(b[1] - b[4] for a, b in rows) == 1708051
    assert sum(b[10] for a, b in rows) == 11465
    _, score, d, q, slots, _ = (HERE / "tables.txt").read_text().splitlines()[0].split()
    assert list(map(int, [d, q])) == [sum(a[j] for a, b in rows[:117]) for j in (7, 8)]
    assert int(score) == 8 * int(d) - 2 * int(q)
    print(
        "split m D Q terminalHits anchorEnds storedExtra P1..P8 H0..H8 short LONG emittedBytes shortBytes changes internal maxEditedSlots maxDenseSlots"
    )
    for name, s in c.splits():
        sub = rows[s]
        a, b = ([sum(col) for col in zip(*tab, strict=True)] for tab in zip(*sub, strict=True))
        print(
            name,
            a[1],
            *a[7:],
            b[4],
            b[1] - b[4],
            *b[5:7],
            *b[10:],
            *(max(y[j] for x, y in sub) for j in (8, 9)),
        )
    tot = sum(b[1] - b[4] for a, b in rows) * 4 / 1e6
    short = (c.M - tot) * SHORT
    held = WARM - short - tot * LONG
    assert isclose(PAGE + short + tot * LONG + held, c.MS["spelling"])
    print("same 10t_direct W M chase wire page_ms warm_ms overall_row prospective_short long")
    print(c.fmt([c.WALL, c.M, c.CHASE, c.WIRE, PAGE, WARM, c.SPELL, SHORT, LONG]))
    print("core_ms short long fixed_residual need3 need10")
    print(c.fmt([short, tot * LONG, held, NEED * c.M, c.need(c.GOAL) * c.M]))
    return rows, prev


def savings(f, ratio, per_cut, wire=c.WIRE):
    """Net core ns per original row at a fixed physical graph size."""
    return f * (c.CHASE + per_cut) - wire * (ratio - 1)


def required(f, ratio, need=NEED, wire=c.WIRE):
    """Solve for the minimum spelling saving per removed short command."""
    return (need + wire * (ratio - 1)) / f - c.CHASE


def check(f, r, per_cut):
    """Verify the transfer against the release-specific executable planner."""
    # Charge the incremental VM wire time only to the variable row term.
    a = c.P.predict(
        c.plan.IdeaSpec(
            name="short removal",
            price_deltas={
                "chase_or_walk": f"{1 - f}x",
                "spelling": f"{1 - per_cut * f * c.M / c.MS['spelling']}x",
            },
            extra_ms_x1=(r - 1) * c.WIRE * c.M / 4,
            chase_l2_curvature=False,
        ),
        c.DIRECT,
    )
    assert isclose(a["predicted"]["wall_ms"], c.wall(savings(f, r, per_cut)), abs_tol=1e-6)


def medians(times, k):
    """Collapse the twelve complete rotations without trimming observations."""
    assert min(times) > 0 and len(times) == 12 * k
    return tuple(median(times[j::k]) for j in range(k))


def extract(rows, mode):
    """Join paid wire pairs and writer rotations by checked physical block."""
    pairs = []
    for (a, b), w, z in zip(
        rows, inputs(HERE / (mode + ".tsv")), inputs(HERE / (mode + ".emit")), strict=True
    ):
        assert w[:8] == a[:6] + a[7:9] and z[:12] == b
        pairs.append((*medians(w[8:], 2), *medians(z[12:], 4), a[1], a[7], b[4]))
    return pairs


def metrics(total, which):
    """Return matched ratios, inferred writer saving and remaining allowance."""
    u, v, b, q, d, s, m, cuts, short = total
    x = (q, d)[which]
    f = cuts / m
    ratio = v / u
    saving = (b - x) * short / (s * cuts) * SHORT
    return ratio, x / b, saving, savings(f, ratio, saving) - NEED


def intervals(sample):
    """Pair both sites by block in every conditional bootstrap sample."""
    rng = random.Random(20261224)
    data = [[], []]
    for _ in range(10_000):
        total = [sum(z) for z in zip(*rng.choices(sample, k=len(sample)), strict=True)]
        for j in range(2):
            data[j].append(metrics(total, j))
    return [[(a[249], a[9749]) for a in map(sorted, zip(*rows, strict=True))] for rows in data]


def earlier(mode, prev):
    """Check where the revised charge would have stopped the complete layers."""
    path = PREV / ("scalar-" + mode + ".tsv")
    group = []
    for r, record in zip(inputs(path), prev, strict=True):
        assert r[1:6] == record[0] and r[6:8] == list(record[1:3])
        group.append(medians(r[8:], 2))
    a, b = [sum(z) for z in zip(*group[117:], strict=True)]
    f = sum(x[1] for x in prev[117:]) / sum(x[0][0] for x in prev[117:])
    print(
        "closed-C held D/m ratio min_short row_slack kernel_slack",
        c.fmt(
            [
                f,
                b / a,
                required(f, b / a),
                savings(f, b / a, c.SPELL) - NEED,
                savings(f, b / a, SHORT) - NEED,
            ]
        ),
    )


def analyze(mode, rows, prev):
    """Emit raw times and the decision inequalities in one layout."""
    print("layout", mode)
    earlier(mode, prev)
    pairs = extract(rows, mode)
    for name, sub in c.splits():
        block = pairs[sub]
        total = [sum(col) for col in zip(*block, strict=True)]
        u, v, b, q, d, s, m, cuts, short = total
        f = cuts / m
        r = v / u
        ci = intervals(block)
        print(
            name,
            "counts D/m maxWire(row short) slack(row short lowWire highWire) minShort3 minShort10",
        )
        print(
            c.fmt(
                [
                    f,
                    *[1 + savings(f, 1, t) / c.WIRE - NEED / c.WIRE for t in (c.SPELL, SHORT)],
                    savings(f, r, c.SPELL) - NEED,
                    *[savings(f, r, SHORT, p) - NEED for p in (c.WIRE, 0.294, 0.453)],
                    required(f, r),
                    required(f, r, c.need(c.GOAL)),
                ]
            )
        )
        print("ms stockWire trialWire B Q M S")
        print(c.fmt([u / 1e6, v / 1e6, *[z / 3e6 for z in [b, q, d, s]]]))
        check(f, r, SHORT)
        for i, arm in enumerate(("Q", "M")):
            ratio, x, per, slack = metrics(total, i)
            check(f, ratio, per)
            warm = WARM * (1 - x) / (c.M * f)
            amount = savings(f, r, per)
            # If even free extra wire cannot reach a goal, max new cost is negative.
            print(arm, "wire, emit, inferred_ns/cut, slack/ns/m each [2.5% 97.5%]")
            print(
                c.fmt(
                    [
                        n
                        for a, bounds in zip((ratio, x, per, slack), ci[i], strict=True)
                        for n in (a, *bounds)
                    ]
                )
            )
            print(
                "per(2.98 3.02 warm) warm_slack wall pct_gain core_ms_short3 core_ms_short10 allowedExtra_wire"
            )
            print(
                c.fmt(
                    [
                        per * min(CYC) / 3,
                        per * max(CYC) / 3,
                        warm,
                        savings(f, r, warm) - NEED,
                        c.wall(amount),
                        100 * (1 - c.wall(amount) / c.WALL),
                        -slack * c.M,
                        (c.need(c.GOAL) - amount) * c.M,
                        f * (c.CHASE + per) - NEED,
                    ]
                )
            )


if __name__ == "__main__":
    rows, prev = counts()
    for mode in ["default", "jcc32"]:
        analyze(mode, rows, prev)
