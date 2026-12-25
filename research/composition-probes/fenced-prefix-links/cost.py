#!/usr/bin/env python3
"""Charge extra work to physical rows while deleting only logical visits."""

from collections import Counter
from csv import DictReader
from math import isclose
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
MAP = HERE.parents[1] / "cost-map"
sys.path.insert(0, str(MAP))
import plan

DIRECT = "10t_direct"
P = plan.CostPlanner(release="0.5.35")
X = P.predict(plan.IdeaSpec(name="same"), DIRECT)
WEIGHT = P._base_stage_table(DIRECT)
MS = {k: v["base_ms"] for k, v in X["stages"].items()}
WALL = X["baseline"]["wall_ms"]
GOAL = 4 * P.c1["out_bytes_all"] / 1e7
K = X["predicted"]["kappa_worker"]
A = plan.COMPOSITION_OVERLAP_ALPHA
M = 4 * P.c1["m"] / 1e6
WIRE = MS["wiring"] * WEIGHT["wiring"]["weights"]["m"] / M
CHASE = MS["chase_or_walk"] / M
SPELL = MS["spelling"] * WEIGHT["spelling"]["weights"]["m"] / M
# Pair sensitivity from 22 December, section 6.5. Hold its absolute
# per-avoided-code contribution fixed. Do not change the common baseline.
RATES = [CHASE + SPELL, CHASE + SPELL - 117 / M, CHASE + 0.107 / 0.1979]


def need(target):
    """Compute the minimum x4 net saving per physical row for a wall target."""
    return (WALL - target) / (K * (1 - A) * M)


def wall(ns):
    """Convert an x4 per-row saving to wall ms, applying overlap once."""
    return WALL - K * M * (ns - A * max(0, ns))


def budget(d, m, target=WALL * 0.97):
    """Give the maximum new price per physical row in three sensitivity cases."""
    return [r * d / m - need(target) for r in RATES]


def rows(file):
    """Read one pinned TSV from the planner."""
    with (MAP / "results" / file).open() as f:
        return list(DictReader(f, delimiter="\t"))


def census():
    """Reconcile the structural observations with both planner panels."""
    panel = rows("all-corpora-blocks.tsv")
    active = [r for r in panel if int(r["is_open_10t"])]
    assert Counter(r["corpus"] for r in active) == {"wikidata": 233}
    print(
        "10T bypass",
        sorted(Counter(r["corpus"] for r in panel if not int(r["is_open_10t"])).items()),
    )
    bs = [r for r in rows("block-costs.tsv") if int(r["is_open"])]
    lines = (HERE / "oracle.txt").read_text().splitlines()
    assert len(lines) == 4 * len(bs) == 932
    arms = {k: [] for k in "ABC"}
    for i, (r, b) in enumerate(zip(active, bs, strict=True)):
        a, j, m, bands, dictionary, bits, mark = lines[4 * i].split()
        row = list(map(int, [m, bands, dictionary, bits, mark]))
        assert a == "m" and i == int(j) and b["block"] == r["block"]
        assert m == b["m"] == r["m"] and bands == b["bands"]
        assert 0 <= row[-1] < row[0] <= 1 << row[3]
        for t, tag in enumerate("ABC", 1):
            k, *rest = lines[4 * i + t].split()
            j, ok, slots, used, d, q, h0, h1, h2, h3, h4 = map(int, rest)
            assert j == i and k == tag and slots <= 12000 and used <= slots
            assert ok == (slots + row[2] <= min(65535, (2**32 - 1) >> row[3]))
            assert int(m) == h0 + h1 + 2 * h2 + 3 * h3 + 4 * h4
            assert h2 + 2 * h3 + 3 * h4 == d <= q <= int(m)
            arms[k].append((row, d, q, ok, slots, used, h0, h1, h2, h3, h4))
    for line in (HERE / "tables.txt").read_text().splitlines():
        k, d, q, _ = line.split()
        assert (int(d), int(q)) == tuple(sum(r[i] for r in arms[k][:117]) for i in [1, 2])
    return arms


def align(f, ratio):
    """Check this independent budget inversion against an actual planner call."""
    # Independent reconstruction via the original planner. Keep m fixed.
    x = P.predict(
        plan.IdeaSpec(
            name="staged closures",
            price_deltas={
                "chase_or_walk": f"{1 - f}x",
                "spelling": f"{1 - f * WEIGHT['spelling']['weights']['m']}x",
            },
            extra_ms_x1=(ratio - 1) * WIRE * M / 4,
            chase_l2_curvature=False,
        ),
        DIRECT,
    )
    ns = RATES[0] * f - (ratio - 1) * WIRE
    assert isclose(x["delta"]["wall_pct"], 100 * (wall(ns) / WALL - 1), abs_tol=1e-7)


def splits():
    """Return the locked training, held and combined slices."""
    return [("train", slice(0, 117)), ("held", slice(117, 233)), ("all", slice(None))]


def fmt(xs):
    """Format numerical observations at a uniform precision."""
    return " ".join(f"{x:.6f}" for x in xs)


def timing(path, ref):
    """Verify timing row identities and price matched median ratios."""
    times = []
    for i, (line, row) in enumerate(zip(path.read_text().splitlines(), ref, strict=True)):
        index, *r = map(int, line.split())
        assert index == i and r[:5] == row[0] and r[5:7] == list(row[1:3])
        assert len(r) == 31 and min(r[7:]) > 0
        times.append((median(r[7::2]), median(r[8::2])))
    print(
        "layout split base_ms trial_ms ratio extra_ns/row net_cpu fixed117_cpu old_pair_cpu wall_ms pct pct294 pct453"
    )
    for name, s in splits():
        b, t = [sum(x) / 1e6 for x in zip(*times[s], strict=True)]
        f = sum(r[1] for r in ref[s]) / sum(r[0][0] for r in ref[s])
        ratio = t / b
        align(f, ratio)
        extra = WIRE * (ratio - 1)
        saved = [f * r - extra for r in RATES]
        gain = [
            100 * (1 - wall(f * RATES[0] - p * (ratio - 1)) / WALL) for p in (WIRE, 0.294, 0.453)
        ]
        print(
            path.stem,
            name,
            fmt([b, t, ratio, extra, *[x * M for x in saved], wall(saved[0]), *gain]),
        )


if __name__ == "__main__":
    arms = census()
    print(
        "baseline target wire chase spell rates (optimistic fixed117 pair)",
        fmt([WALL, GOAL, WIRE, CHASE, SPELL, *RATES]),
    )
    print("net ns/m for 3%, 10GB/s", fmt([need(WALL * 0.97), need(GOAL)]))
    print(
        "table split m eligible slots used D Q H0 H1 H2 H3 H4 D% Q% free_optimistic_ms budgets3(optimistic fixed117 pair) max_ratio budget10"
    )
    for tag, blocks in arms.items():
        for name, s in splits():
            sub = blocks[s]
            m = sum(r[0][0] for r in sub)
            d, q, ok, *h = [sum(r[i] for r in sub) for i in [1, 2, 3, 6, 7, 8, 9, 10]]
            assert all(r[4:6] == sub[0][4:6] for r in sub)
            prices = budget(d, m)
            align(d / m, 1.0)
            print(
                tag,
                name,
                m,
                ok,
                *sub[0][4:6],
                d,
                q,
                *h,
                fmt(
                    [
                        100 * d / m,
                        100 * q / m,
                        wall(RATES[0] * d / m),
                        *prices,
                        1 + prices[0] / WIRE,
                        budget(d, m, GOAL)[0],
                    ]
                ),
            )
    for file in sys.argv[1:]:
        timing(Path(file), arms["C"])
