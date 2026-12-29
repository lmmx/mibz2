"""Conditional reversals. No new timing or changes to the frozen decision."""

import random
from statistics import median

from ledger import HERE, census, c, split


def evaluate(path, rows):
    pairs = []
    for line in path.read_text().splitlines():
        data = list(map(int, line.split()))[10:]
        assert len(data) == 24 and min(data) > 0
        pairs.append((median(data[::2]), median(data[1::2])))
    _, s, counts, x = list(split(rows))[1]
    _, e, j, _, heads, a, b, both, _ = counts
    v = x.m - e - j
    fusion = j - a - b + both
    assert 0 <= fusion <= j
    q = pairs[s]

    def ratio(ps):
        return sum(b for _, b in ps) / sum(a for a, _ in ps)

    r = ratio(q)
    # Conditional on these VM pairs and this WD mix. This says nothing
    # about transfer to the i9. Resample whole block pairs together.
    rng = random.Random(20261224)
    ratios = sorted(ratio(rng.choices(q, k=len(q))) for _ in range(10_000))
    print(path.stem, "ratio/p025/p975", c.fmt([r, ratios[249], ratios[9749]]))
    print("held crossover wire_ns", c.fmt([x.slack() / (r - 1)]))
    print(
        "held full-fusion slack3 central/fixed/pair",
        c.fmt([x.slack(r, fused=1, rate=z) for z in c.RATES]),
    )
    # After granting the full per-deleted-visit saving, the residual tape
    # for the paid V would be 2V. Keeping addresses makes that 4V instead.
    # One extra 2V write plus read, and a read per side label. Wrote side
    # labels inside the constructor, never price those writes twice.
    cross = 4 * v + 2 * heads
    budget = x.slack(r, fused=fusion / j)
    print(
        "held visits, fused literal-only upper count, extra logical crossing bytes",
        v,
        fusion,
        cross,
    )
    print(
        "literal-only residual ns/m, maximum ns/remaining visit, required GB/s if serial",
        c.fmt([budget, budget * x.m / v, cross / (budget * x.m) if budget > 0 else float("inf")]),
    )
    print(
        "held incremental allocation before pages rounded, side bytes and tape bytes",
        2 * x.m,
        4 * v - 2 * x.m,
    )
    print(
        "10GB/s shortfall core-ms if all fused and readout additions free",
        c.fmt([-x.slack(r, target=c.GOAL, fused=1) * c.M]),
    )


if __name__ == "__main__":
    ref = census()["B"]
    for file in ["default.tsv", "jcc32.tsv"]:
        evaluate(HERE / file, ref)
